//! Крошечный декодер protobuf wire-формата: нужен только для Battle.net product.db.
//! Схема полей совпадает с тем, что использует Lutris (lutris/util/battlenet/product_db.py).

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq)]
pub enum PbValue<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
    Fixed,
}

pub fn fields(data: &[u8]) -> Result<Vec<(u32, PbValue<'_>)>, CoreError> {
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < data.len() {
        let (key, n) = read_varint(data, i)?;
        i = n;
        let num = (key >> 3) as u32;
        let wire = (key & 7) as u8;
        if num == 0 {
            return Err(CoreError::new("pb: номер поля 0"));
        }
        match wire {
            0 => {
                let (v, n) = read_varint(data, i)?;
                i = n;
                out.push((num, PbValue::Varint(v)));
            }
            1 => {
                if i + 8 > data.len() {
                    return Err(CoreError::new("pb: обрезано fixed64"));
                }
                i += 8;
                out.push((num, PbValue::Fixed));
            }
            2 => {
                let (len, n) = read_varint(data, i)?;
                i = n;
                let len = len as usize;
                if i + len > data.len() {
                    return Err(CoreError::new("pb: обрезанное поле"));
                }
                out.push((num, PbValue::Bytes(&data[i..i + len])));
                i += len;
            }
            5 => {
                if i + 4 > data.len() {
                    return Err(CoreError::new("pb: обрезано fixed32"));
                }
                i += 4;
                out.push((num, PbValue::Fixed));
            }
            other => return Err(CoreError::new(format!("pb: неизвестный wire-тип {other}"))),
        }
    }
    Ok(out)
}

fn read_varint(data: &[u8], mut i: usize) -> Result<(u64, usize), CoreError> {
    let mut result: u64 = 0;
    let mut shift = 0u32;
    loop {
        if i >= data.len() {
            return Err(CoreError::new("pb: обрезанный varint"));
        }
        let b = data[i];
        i += 1;
        if shift < 64 {
            result |= ((b & 0x7f) as u64) << shift;
        }
        if b & 0x80 == 0 {
            return Ok((result, i));
        }
        shift += 7;
        if shift > 70 {
            return Err(CoreError::new("pb: слишком длинный varint"));
        }
    }
}

pub fn bytes_field<'a>(fields: &[(u32, PbValue<'a>)], num: u32) -> Option<&'a [u8]> {
    fields.iter().find_map(|(n, v)| match (n, v) {
        (n, PbValue::Bytes(b)) if *n == num => Some(*b),
        _ => None,
    })
}

pub fn varint_field(fields: &[(u32, PbValue<'_>)], num: u32) -> Option<u64> {
    fields.iter().find_map(|(n, v)| match (n, v) {
        (n, PbValue::Varint(x)) if *n == num => Some(*x),
        _ => None,
    })
}

pub fn str_field<'a>(fields: &[(u32, PbValue<'a>)], num: u32) -> Option<&'a str> {
    bytes_field(fields, num).and_then(|b| std::str::from_utf8(b).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_string_and_varint() {
        // field 1 (bytes) = "hi", field 2 (varint) = 1
        let data = [0x0a, 0x02, b'h', b'i', 0x10, 0x01];
        let f = fields(&data).unwrap();
        assert_eq!(str_field(&f, 1), Some("hi"));
        assert_eq!(varint_field(&f, 2), Some(1));
    }
}

use super::value_ops::type_name_for;
use super::*;

pub(super) fn parse_input(raw: &str, ty: Type, span: Span) -> Result<Value, RunError> {
    let invalid = || {
        Machine::error_code(
            DiagnosticCode::TypeMismatch,
            span,
            format!("cannot read {raw:?} as {}", type_name_for(ty)),
        )
    };
    match ty {
        Type::Integer => raw
            .trim()
            .parse::<i64>()
            .map(Value::Integer)
            .map_err(|_| invalid()),
        Type::Real => match raw.trim().replace(',', ".").parse::<f64>() {
            Ok(value) if value.is_finite() => Ok(Value::Real(value)),
            _ => Err(invalid()),
        },
        Type::Character => Ok(Value::Character(raw.to_owned())),
        Type::Logical => match canonical(raw.trim()).as_str() {
            "ΑΛΗΘΗΣ" => Ok(Value::Logical(true)),
            "ΨΕΥΔΗΣ" => Ok(Value::Logical(false)),
            _ => Err(invalid()),
        },
    }
}

/// Split multiple console values on whitespace, allowing quoted text fields.
pub(super) fn console_fields(line: &str) -> io::Result<Vec<String>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidInput, "invalid quoted input field");
    let mut characters = line.chars().peekable();
    let mut fields = Vec::new();
    while let Some(&character) = characters.peek() {
        if character.is_whitespace() {
            characters.next();
            continue;
        }
        let mut field = String::new();
        if character == '"' {
            characters.next();
            loop {
                match characters.next() {
                    Some('"') if characters.peek() == Some(&'"') => {
                        characters.next();
                        field.push('"');
                    }
                    Some('"') => break,
                    Some(character) => field.push(character),
                    None => return Err(invalid()),
                }
            }
            if characters
                .peek()
                .is_some_and(|character| !character.is_whitespace())
            {
                return Err(invalid());
            }
        } else {
            while characters
                .peek()
                .is_some_and(|character| !character.is_whitespace())
            {
                field.push(characters.next().expect("peeked character"));
            }
        }
        fields.push(field);
    }
    Ok(fields)
}

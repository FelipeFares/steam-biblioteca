//! Errors of the system, which Windows gives in its own language and with codes, in words for the user.

use std::io::{Error, ErrorKind};

pub fn why(e: &Error) -> String {
    // ERROR_SHARING_VIOLATION and ERROR_LOCK_VIOLATION
    if cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)) {
        return "outro programa está usando o arquivo".into();
    }
    match e.kind() {
        ErrorKind::NotFound => "o arquivo ou a pasta não existe".into(),
        ErrorKind::PermissionDenied => "o acesso foi negado".into(),
        ErrorKind::StorageFull => "o disco está cheio".into(),
        _ => e.raw_os_error().map_or_else(|| format!("erro do sistema: {e}"), |n| format!("erro {n} do sistema")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_in_portuguese() {
        let missing = std::fs::read(std::env::temp_dir().join("estante-nao-existe")).unwrap_err();
        assert_eq!(why(&missing), "o arquivo ou a pasta não existe");
        assert_eq!(why(&ErrorKind::PermissionDenied.into()), "o acesso foi negado");
        assert_eq!(why(&Error::from_raw_os_error(9999)), "erro 9999 do sistema");
        if cfg!(windows) {
            assert_eq!(why(&Error::from_raw_os_error(32)), "outro programa está usando o arquivo");
        }
    }
}

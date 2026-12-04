//! Cifrado de la key de Deepgram con DPAPI: solo este usuario de Windows en esta PC la puede
//! descifrar, sin contraseña maestra. En `config.json` queda como base64 del blob cifrado.

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;

#[cfg(windows)]
mod dpapi {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
        CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 }
    }

    /// Copia lo que devolvio DPAPI y libera su buffer.
    unsafe fn take(out: CRYPT_INTEGER_BLOB) -> Vec<u8> {
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as _)));
        v
    }

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptProtectData(&blob(plain), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take(out))
        }
    }

    pub fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            CryptUnprotectData(&blob(sealed), None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
            Some(take(out))
        }
    }
}

// Fuera de Windows (solo los tests de CI en otra plataforma): sin cifrar.
#[cfg(not(windows))]
mod dpapi {
    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        Some(plain.to_vec())
    }
    pub fn unprotect(sealed: &[u8]) -> Option<Vec<u8>> {
        Some(sealed.to_vec())
    }
}

pub fn seal(plain: &str) -> Option<String> {
    dpapi::protect(plain.as_bytes()).map(|b| B64.encode(b))
}

pub fn open(sealed: &str) -> Option<String> {
    let b = B64.decode(sealed).ok()?;
    String::from_utf8(dpapi::unprotect(&b)?).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn ida_y_vuelta() {
        let s = super::seal("dg_secreta").unwrap();
        assert!(!s.contains("dg_secreta"));
        assert_eq!(super::open(&s).as_deref(), Some("dg_secreta"));
        assert_eq!(super::open("no es base64!"), None);
    }
}

//! libsecret is synchronous. Only the background Spotify worker calls this module.
use std::{
    ffi::{CStr, CString, c_char, c_void},
    ptr::{null, null_mut},
};
type Ptr = *mut c_void;
type Str = *const c_char;

#[link(name = "libsecret-1.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn secret_schema_new(name: Str, flags: i32, ...) -> Ptr;
    fn secret_schema_unref(schema: Ptr);
    fn secret_password_store_sync(
        schema: Ptr,
        collection: Str,
        label: Str,
        password: Str,
        cancellable: Ptr,
        error: *mut Ptr,
        ...
    ) -> i32;
    fn secret_password_lookup_sync(
        schema: Ptr,
        cancellable: Ptr,
        error: *mut Ptr,
        ...
    ) -> *mut c_char;
    fn secret_password_clear_sync(schema: Ptr, cancellable: Ptr, error: *mut Ptr, ...) -> i32;
    fn secret_password_free(password: *mut c_char);
}
#[link(name = "libglib-2.0.so.0", kind = "dylib", modifiers = "+verbatim")]
unsafe extern "C" {
    fn g_error_free(error: Ptr);
}

const FAIL: &str = "Linux keyring unavailable. Unlock it to remember Spotify.";
enum Action<'a> {
    Load,
    Save(&'a str),
    Clear,
}
fn access(key: &CStr, action: Action) -> Result<Option<String>, String> {
    let password = match action {
        Action::Save(s) => Some(CString::new(s).map_err(|_| FAIL)?),
        _ => None,
    };
    let mut err: Ptr = null_mut();
    let attr = c"account".as_ptr();
    // All C strings live through the synchronous calls. Attribute type 0 is
    // SECRET_SCHEMA_ATTRIBUTE_STRING. Each variadic list ends in a null pointer.
    unsafe {
        let schema = secret_schema_new(
            c"org.waveterm.Spotify".as_ptr(),
            0,
            attr,
            0i32,
            null::<c_char>(),
        );
        if schema.is_null() {
            return Err(FAIL.into());
        }
        let mut value = None;
        let mut ok = true;
        match action {
            Action::Load => {
                let p = secret_password_lookup_sync(
                    schema,
                    null_mut(),
                    &mut err,
                    attr,
                    key.as_ptr(),
                    null::<c_char>(),
                );
                if !p.is_null() {
                    value = Some(CStr::from_ptr(p).to_string_lossy().into_owned());
                    secret_password_free(p);
                }
            }
            Action::Save(_) => {
                ok = secret_password_store_sync(
                    schema,
                    null(),
                    c"WaveTerm Spotify sign-in".as_ptr(),
                    password.as_ref().unwrap().as_ptr(),
                    null_mut(),
                    &mut err,
                    attr,
                    key.as_ptr(),
                    null::<c_char>(),
                ) != 0;
            }
            Action::Clear => {
                secret_password_clear_sync(
                    schema,
                    null_mut(),
                    &mut err,
                    attr,
                    key.as_ptr(),
                    null::<c_char>(),
                );
            }
        }
        secret_schema_unref(schema);
        if !err.is_null() {
            g_error_free(err);
            return Err(FAIL.into());
        }
        if !ok {
            return Err(FAIL.into());
        }
        Ok(value)
    }
}
pub fn load() -> Result<Option<String>, String> {
    access(c"default", Action::Load)
}
pub fn save(value: &str) -> Result<(), String> {
    access(c"default", Action::Save(value)).map(|_| ())
}
pub fn clear() -> Result<(), String> {
    access(c"default", Action::Clear)?;
    if load()?.is_some() {
        return Err("Could not remove Spotify from the keyring. Unlock it and retry.".into());
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires a desktop keyring"]
    fn temporary_entry() {
        let k = CString::new(format!("waveterm-test-{}", rand::random::<u64>())).unwrap();
        access(&k, Action::Save("local-test")).unwrap();
        let read = access(&k, Action::Load);
        access(&k, Action::Save("rotated")).unwrap();
        let updated = access(&k, Action::Load);
        access(&k, Action::Clear).unwrap();
        assert_eq!(read.unwrap().as_deref(), Some("local-test"));
        assert_eq!(updated.unwrap().as_deref(), Some("rotated"));
        assert!(access(&k, Action::Load).unwrap().is_none())
    }
}

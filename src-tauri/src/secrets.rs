use keyring::Entry;
use secrecy::{ExposeSecret, SecretString};
use thiserror::Error;

const SERVICE: &str = "com.yourorg.meeting-transcribe/azure";
const USER_KEY: &str = "subscription_key";
const USER_REGION: &str = "region";

#[derive(Error, Debug)]
pub enum SecretError {
    #[error("credential store error: {0}")]
    Store(#[from] keyring::Error),
    #[error("credentials not configured")]
    Missing,
}

pub fn set_azure_credentials(key: &str, region: &str) -> Result<(), SecretError> {
    Entry::new(SERVICE, USER_KEY)?.set_password(key)?;
    Entry::new(SERVICE, USER_REGION)?.set_password(region)?;
    Ok(())
}

pub fn get_azure_credentials() -> Result<(SecretString, String), SecretError> {
    let key = Entry::new(SERVICE, USER_KEY)?
        .get_password()
        .map_err(|_| SecretError::Missing)?;
    let region = Entry::new(SERVICE, USER_REGION)?
        .get_password()
        .map_err(|_| SecretError::Missing)?;
    Ok((SecretString::new(key), region))
}

pub fn has_azure_credentials() -> bool {
    match get_azure_credentials() {
        Ok((k, r)) => !k.expose_secret().is_empty() && !r.is_empty(),
        Err(_) => false,
    }
}

pub fn clear_azure_credentials() -> Result<(), SecretError> {
    let _ = Entry::new(SERVICE, USER_KEY)?.delete_password();
    let _ = Entry::new(SERVICE, USER_REGION)?.delete_password();
    Ok(())
}

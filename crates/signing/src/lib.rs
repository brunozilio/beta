pub struct Signing<'a> {
    pub method: &'a str,
    pub url: &'a str,
    pub user: &'a str,
    pub secret: &'a str,
    pub now_ms: i64,
    pub nonce: &'a str,
}

pub trait Signer: Send + Sync {
    fn scheme(&self) -> &str;

    fn sign(&self, signing: &Signing) -> Result<String, String>;
}

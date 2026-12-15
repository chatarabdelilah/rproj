use anyhow::{Context, Result, ensure};
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    sha256: String,
    signature: String,
}

fn decode<const N: usize>(hex: &str) -> Result<[u8; N]> {
    ensure!(
        hex.len() == 2 * N
            && hex
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "Invalid update manifest or public key encoding"
    );
    let mut bytes = [0; N];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)?;
    }
    Ok(bytes)
}

pub(super) fn verify(body: &str, filename: &str, keys: &str) -> Result<String> {
    let Manifest { sha256, signature } =
        serde_json::from_str(body).context("Invalid rproj update manifest")?;
    decode::<32>(&sha256)?;
    let signature = decode::<64>(&signature)?;
    // The local filename binds product, release version, platform and installer type.
    let message = format!("rproj-community-alpha-v1\n{filename}\n{sha256}\n");
    let mut authorized = false;
    for key in keys.split(',') {
        let public = decode::<65>(key)?;
        ensure!(public[0] == 4, "Expected an uncompressed update public key");
        authorized |= UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public)
            .verify(message.as_bytes(), &signature)
            .is_ok();
    }
    ensure!(
        authorized,
        "The update manifest signature is not authorized by this rproj build."
    );
    Ok(sha256)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_signer_vector_binds_release_and_digest_and_supports_rotation() {
        // Generated with scripts/windows-update-manifest.ps1 and an ephemeral CNG key.
        let key = "04a55af164a3374d6560c7d07e44f87c2717735909b7069ae4f21aea366ad7872249442c34e9f01ee05a63308abcb8644db8e780d613626910671b5541026ccaf9";
        let name = "rproj-0.27.0-windows-x86_64-community-setup.exe";
        let body = r#"{"sha256":"abababababababababababababababababababababababababababababababab","signature":"4d0878e79b15b9d5a07fe936ba97edf45c8bb9cbd3a82faf21470f38fb59abd6300438ed4e7f4700b46361e172dc60f5dea8ff1496226e6fb300bd7c9012d4f9"}"#;
        let other = format!("04{}", "00".repeat(64));
        assert_eq!(
            verify(body, name, &format!("{other},{key}")).unwrap(),
            "ab".repeat(32)
        );
        for invalid in ["", "04", &other] {
            assert!(verify(body, name, invalid).is_err());
        }
        assert!(verify(body, &name.replace("27", "28"), key).is_err());
        assert!(verify(&body.replace("abab", "abcd"), name, key).is_err());
        assert!(verify(&body.replace("4d08", "4d09"), name, key).is_err());
        assert!(verify(&body.replace("sha256", "url"), name, key).is_err());
    }
}

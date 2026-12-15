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
        // Generated with package-desktop.ps1 -CommunityKeyName and a disposable CNG key.
        let key = "04a6dc3c7225b088bce4131fe7ee03e801e9a475258d218916777673e238d74f87bf8e4ddb2d20437bad4394f752aaa6db26d99f359edcf2c6856c06ca6d1feb20";
        let name = "rproj-0.26.0-windows-x86_64-community-setup.exe";
        let body = r#"{"sha256":"ca0b1c7cc892015afe5b604afea207131dbd44d772498c063934d52fce6d4211","signature":"fea220e0e6a1b49cf43605387d51e5812ba24788db4632a55a23da13f047fce186dd8ea5254b1dd4c2ab65654803467b27b4b380db0921330fe319e1d364884a"}"#;
        let other = format!("04{}", "00".repeat(64));
        assert_eq!(
            verify(body, name, &format!("{other},{key}")).unwrap(),
            "ca0b1c7cc892015afe5b604afea207131dbd44d772498c063934d52fce6d4211"
        );
        for invalid in ["", "04", &other] {
            assert!(verify(body, name, invalid).is_err());
        }
        assert!(verify(body, &name.replace("26", "28"), key).is_err());
        assert!(verify(&body.replace("ca0b", "ca0c"), name, key).is_err());
        assert!(verify(&body.replace("fea2", "fea3"), name, key).is_err());
        assert!(verify(&body.replace("sha256", "url"), name, key).is_err());
    }
}

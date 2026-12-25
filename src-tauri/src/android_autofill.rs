#![cfg(target_os = "android")]

use crate::crypto::decrypt_bytes;
use crate::vault::VaultData;
use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use serde::Serialize;
use std::fs;
use zeroize::Zeroize;

#[derive(Serialize)]
struct AutofillEntry {
    id: String,
    title: String,
    username: String,
    password: String,
    url: String,
    favorite: bool,
}

#[derive(Serialize)]
struct AutofillResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    entries: Option<Vec<AutofillEntry>>,
}

fn error_json(msg: impl Into<String>) -> String {
    serde_json::to_string(&AutofillResult {
        ok: false,
        error: Some(msg.into()),
        entries: None,
    })
    .unwrap_or_else(|_| r#"{"ok":false,"error":"Serialization error"}"#.to_string())
}

fn unlock_and_serialize(vault_path: &str, master_password: &str) -> String {
    let raw = match fs::read(vault_path) {
        Ok(b) => b,
        Err(e) => return error_json(format!("Could not read vault file: {e}")),
    };

    let (mut key, mut salt, mut plaintext) = match decrypt_bytes(&raw, master_password) {
        Ok(v) => v,
        Err(err) => return error_json(err),
    };

    let parsed = serde_json::from_slice::<VaultData>(&plaintext);
    key.zeroize();
    salt.zeroize();
    plaintext.zeroize();

    let mut data = match parsed {
        Ok(d) => d,
        Err(e) => return error_json(format!("Corrupted vault data: {e}")),
    };

    let mut entries: Vec<AutofillEntry> = data
        .entries
        .iter()
        .map(|e| AutofillEntry {
            id: e.id.clone(),
            title: e.title.clone(),
            username: e.username.clone(),
            password: e.password.clone(),
            url: e.url.clone(),
            favorite: e.favorite,
        })
        .collect();

    data.zeroize();

    entries.sort_by(|a, b| {
        b.favorite
            .cmp(&a.favorite)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    let mut result = AutofillResult {
        ok: true,
        error: None,
        entries: Some(entries),
    };
    let json = serde_json::to_string(&result)
        .unwrap_or_else(|_| r#"{"ok":false,"error":"Serialization error"}"#.to_string());

    if let Some(ref mut list) = result.entries {
        for e in list {
            e.password.zeroize();
        }
    }

    json
}

#[no_mangle]
pub extern "system" fn Java_com_local_vaultkey_VaultKeyAutofillBridge_unlockAndListEntries(
    mut env: JNIEnv,
    _class: JClass,
    vault_path: JString,
    master_password: JString,
) -> jstring {
    let path_str = match env.get_string(&vault_path) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };
    let mut pw_str: String = match env.get_string(&master_password) {
        Ok(s) => s.into(),
        Err(_) => String::new(),
    };

    let mut response = if path_str.is_empty() {
        error_json("Vault path is empty")
    } else if pw_str.is_empty() {
        error_json("Enter your master password")
    } else {
        unlock_and_serialize(&path_str, &pw_str)
    };

    pw_str.zeroize();

    let output = env
        .new_string(&response)
        .expect("Failed to allocate JNI string");
    response.zeroize();
    output.into_raw()
}

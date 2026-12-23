//! مفاتيح IGDB في خزنة ويندوز (Windows Credential Manager).
//! ما تنكتب في أي ملف ولا في أي لوق.

use crate::igdb::Credentials;
use keyring::Entry;

fn entry() -> Result<Entry, String> {
    Entry::new("M-Launcher", "igdb").map_err(|_| crate::util::tr("ما قدرت أفتح خزنة ويندوز", "Couldn't open Windows Credential Manager").to_string())
}

fn legacy_entry() -> Option<Entry> {
    Entry::new("MESH-Launcher", "igdb").ok()
}

pub fn save(creds: &Credentials) -> Result<(), String> {
    // الاثنين في قيمة وحدة، بينهم سطر جديد.
    let value = format!("{}\n{}", creds.client_id.trim(), creds.client_secret.trim());
    entry()?
        .set_password(&value)
        .map_err(|_| crate::util::tr("ما قدرت أحفظ المفاتيح في خزنة ويندوز", "Couldn't save the keys in Windows Credential Manager").to_string())
}

pub fn load() -> Option<Credentials> {
    // نقرا من خزنة M-Launcher أول، ولو مو موجودة نكمّل من خزنة MESH-Launcher عشان ما تعيد الإدخال.
    let value = match entry().ok().and_then(|e| e.get_password().ok()) {
        Some(v) if v.is_empty() => return None,
        Some(v) => v,
        None => legacy_entry()?.get_password().ok()?,
    };
    let (client_id, client_secret) = value.split_once('\n')?;
    Some(Credentials {
        client_id: client_id.to_string(),
        client_secret: client_secret.to_string(),
    })
}

pub fn clear() -> Result<(), String> {
    // نخزّن قيمة فاضية لو فيه نسخة قديمة عشان ما يرجع يقراها بدون ما نحذف مفاتيح MESH-Launcher.
    if legacy_entry().and_then(|e| e.get_password().ok()).is_some() {
        return entry()?
            .set_password("")
            .map_err(|_| crate::util::tr("ما قدرت أحذف المفاتيح من خزنة ويندوز", "Couldn't delete the keys from Windows Credential Manager").into());
    }
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(crate::util::tr("ما قدرت أحذف المفاتيح من خزنة ويندوز", "Couldn't delete the keys from Windows Credential Manager").into()),
    }
}

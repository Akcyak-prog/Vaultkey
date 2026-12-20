use crate::vault::{normalize_tags, now_unix, VaultEntry};
use uuid::Uuid;

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Exports entries to a standard CSV compatible with Chrome/Bitwarden and VaultKey re-import.
pub fn export_entries_to_csv(entries: &[VaultEntry]) -> String {
    let mut out = String::from("title,url,username,password,tags,notes,totp_secret,favorite\n");
    for e in entries {
        let tags_joined = e.tags.join(";");
        let fav = if e.favorite { "1" } else { "0" };
        let row = [
            csv_escape(&e.title),
            csv_escape(&e.url),
            csv_escape(&e.username),
            csv_escape(&e.password),
            csv_escape(&tags_joined),
            csv_escape(&e.notes),
            csv_escape(&e.totp_secret),
            fav.to_string(),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

/// Parses RFC 4180 CSV content into rows of fields.
pub fn parse_csv(input: &str) -> Vec<Vec<String>> {
    let s = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = s.chars().peekable();

    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    row.push(field.clone());
                    field.clear();
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    row.push(field.clone());
                    field.clear();
                    if row.iter().any(|x| !x.is_empty()) {
                        rows.push(row.clone());
                    }
                    row.clear();
                }
                '\n' => {
                    row.push(field.clone());
                    field.clear();
                    if row.iter().any(|x| !x.is_empty()) {
                        rows.push(row.clone());
                    }
                    row.clear();
                }
                _ => field.push(c),
            }
        }
    }

    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        if row.iter().any(|x| !x.is_empty()) {
            rows.push(row);
        }
    }

    rows
}

fn find_col(headers: &[String], candidates: &[&str]) -> Option<usize> {
    headers
        .iter()
        .position(|h| candidates.iter().any(|c| h.eq_ignore_ascii_case(c)))
}

/// Imports entries from VaultKey, Chrome/Edge, or Bitwarden CSV exports.
pub fn import_entries_from_csv(csv_text: &str) -> Result<Vec<VaultEntry>, String> {
    let rows = parse_csv(csv_text);
    if rows.len() < 2 {
        return Err("CSV-файл пуст или не содержит записей".to_string());
    }

    let headers: Vec<String> = rows[0].iter().map(|h| h.trim().to_lowercase()).collect();

    let title_idx = find_col(&headers, &["title", "name", "название"]);
    let url_idx = find_col(&headers, &["url", "login_uri", "website"]);
    let user_idx = find_col(&headers, &["username", "login_username", "login", "логин"]);
    let pass_idx = find_col(&headers, &["password", "login_password", "пароль"]);
    let notes_idx = find_col(&headers, &["notes", "note", "заметка"]);
    let tags_idx = find_col(&headers, &["tags", "folder", "теги"]);
    let totp_idx = find_col(&headers, &["totp_secret", "login_totp", "totp"]);
    let fav_idx = find_col(&headers, &["favorite"]);

    let Some(pass_col) = pass_idx else {
        return Err("В CSV не найдена колонка пароля (password / login_password)".to_string());
    };

    let now = now_unix();
    let mut imported = Vec::new();

    for row in &rows[1..] {
        let get = |idx: Option<usize>| -> String {
            idx.and_then(|i| row.get(i))
                .map(|s| s.trim().to_string())
                .unwrap_or_default()
        };

        let password = row
            .get(pass_col)
            .map(|s| s.to_string())
            .unwrap_or_default();
        if password.is_empty() {
            continue;
        }

        let mut title = get(title_idx);
        let url = get(url_idx);
        if title.is_empty() {
            title = if !url.is_empty() {
                url.clone()
            } else {
                "Без названия".to_string()
            };
        }

        let raw_tags = get(tags_idx);
        let tags = normalize_tags(
            raw_tags
                .split([';', ','])
                .map(|s| s.to_string())
                .collect(),
        );

        let fav_raw = get(fav_idx);
        let favorite = matches!(fav_raw.as_str(), "1" | "true" | "TRUE" | "yes");

        imported.push(VaultEntry {
            id: Uuid::new_v4().to_string(),
            title,
            username: get(user_idx),
            password,
            url,
            notes: get(notes_idx),
            tags,
            totp_secret: get(totp_idx),
            favorite,
            created_at: now,
            updated_at: now,
            password_updated_at: now,
        });
    }

    if imported.is_empty() {
        return Err("В CSV не найдено ни одной подходящей записи с паролем".to_string());
    }
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_csv_export_import() {
        let entries = vec![VaultEntry {
            id: "1".into(),
            title: "GitHub, Inc".into(),
            username: "dev@example.com".into(),
            password: "p\"a,ssword123!".into(),
            url: "https://github.com".into(),
            notes: "line1\nline2".into(),
            tags: vec!["dev".into(), "work".into()],
            totp_secret: "GEZDGNBVGY3TQOJQ".into(),
            favorite: true,
            created_at: 100,
            updated_at: 100,
            password_updated_at: 100,
        }];

        let csv = export_entries_to_csv(&entries);
        let imported = import_entries_from_csv(&csv).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].title, "GitHub, Inc");
        assert_eq!(imported[0].password, "p\"a,ssword123!");
        assert_eq!(imported[0].notes, "line1\nline2");
        assert_eq!(imported[0].tags, vec!["dev", "work"]);
        assert_eq!(imported[0].totp_secret, "GEZDGNBVGY3TQOJQ");
        assert!(imported[0].favorite);
    }

    #[test]
    fn imports_chrome_format() {
        let csv = "name,url,username,password,note\nExample,https://example.com,me,secret99,hello\n";
        let imported = import_entries_from_csv(csv).unwrap();
        assert_eq!(imported.len(), 1);
        assert_eq!(imported[0].title, "Example");
        assert_eq!(imported[0].username, "me");
        assert_eq!(imported[0].password, "secret99");
    }
}

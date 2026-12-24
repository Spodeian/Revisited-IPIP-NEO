//! Restoring answers from a backup file, pasted text or a shared results link.

use base64::{Engine as _, engine::general_purpose::STANDARD};

use crate::{
    QuestionnaireState, decode_responses_from_url_code, encode_responses_to_url_code,
    import_responses_from_bson, import_responses_from_csv, import_responses_from_json,
};

/// No supported format could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnreadableBackup;

impl std::fmt::Display for UnreadableBackup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Supported formats: .bson, .json, .csv or base64 BSON text")
    }
}

impl std::error::Error for UnreadableBackup {}

/// Applies a backup to `state`, returning how many answers it restored. `state` is left as
/// it was when nothing can be read.
pub fn import_backup(
    state: &mut QuestionnaireState,
    bytes: &[u8],
) -> Result<usize, UnreadableBackup> {
    let restored = read_backup(state, bytes).ok_or(UnreadableBackup)?;
    state.rebuild_cache();
    Ok(restored)
}

fn read_backup(state: &mut QuestionnaireState, bytes: &[u8]) -> Option<usize> {
    if let Ok(count) = import_responses_from_bson(state, bytes) {
        return Some(count);
    }
    let text = std::str::from_utf8(bytes).ok()?.trim();
    if text.starts_with('{') {
        import_responses_from_json(state, text).ok()
    } else if text.contains(['#', ',']) || text.to_lowercase().contains("item_id") {
        import_responses_from_csv(state, text).ok()
    } else {
        let decoded = STANDARD.decode(text).ok()?;
        import_responses_from_bson(state, &decoded).ok()
    }
}

/// The answers in a shared link's fragment (`#r=…`, `#code=…` or a bare code).
#[must_use]
pub fn shared_link(fragment: &str) -> Option<QuestionnaireState> {
    let fragment = fragment.trim_start_matches('#');
    let mut state = QuestionnaireState::from_embedded_data();
    let code = match fragment
        .strip_prefix("r=")
        .or_else(|| fragment.strip_prefix("code="))
    {
        Some(code) => code,
        // A bare code is as long as a real one. Anything shorter is a page anchor, such as
        // the skip link's `#main-content`, which would also decode into answers.
        None if !fragment.contains('=')
            && fragment.len() >= encode_responses_to_url_code(&state).len() =>
        {
            fragment
        }
        None => return None,
    };
    decode_responses_from_url_code(&mut state, code).ok()?;
    state.rebuild_cache();
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Response, export_to_compressed_bson};
    use crate::{export_to_csv, export_to_json};

    fn answered() -> QuestionnaireState {
        let mut state = QuestionnaireState::from_embedded_data();
        state.answer_question(0, Response::Agree);
        state.answer_question(3, Response::Disagree);
        state
    }

    fn restored(bytes: &[u8]) -> Vec<Option<Response>> {
        let mut state = QuestionnaireState::from_embedded_data();
        assert_eq!(import_backup(&mut state, bytes), Ok(2));
        state.current_responses_snapshot()
    }

    #[test]
    fn every_export_format_imports_again() {
        let source = answered();
        let want = source.current_responses_snapshot();
        let bson = export_to_compressed_bson(&source).unwrap();
        assert_eq!(restored(&bson), want);
        assert_eq!(restored(export_to_json(&source).as_bytes()), want);
        assert_eq!(restored(export_to_csv(&source).as_bytes()), want);
        let text = STANDARD.encode(&bson);
        assert_eq!(restored(text.as_bytes()), want);
    }

    #[test]
    fn unreadable_input_changes_nothing() {
        let mut state = answered();
        let before = state.current_responses_snapshot();
        for bad in [&b"not a backup"[..], b"{}{", b"\xff\xfe", b""] {
            assert_eq!(import_backup(&mut state, bad), Err(UnreadableBackup));
        }
        assert_eq!(state.current_responses_snapshot(), before);
        assert!(UnreadableBackup.to_string().contains(".bson"));
    }

    #[test]
    fn a_shared_link_carries_the_answers() {
        let source = answered();
        let code = encode_responses_to_url_code(&source);
        for fragment in [format!("#r={code}"), format!("code={code}"), code] {
            let shared = shared_link(&fragment).unwrap();
            assert_eq!(
                shared.current_responses_snapshot(),
                source.current_responses_snapshot()
            );
        }
        for bad in ["", "#", "#x=1", "#r=!!", "#main-content"] {
            assert!(shared_link(bad).is_none(), "{bad}");
        }
    }
}

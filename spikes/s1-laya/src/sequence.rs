// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Local copy of the typed-question text layout.
//! The layout is: CLS, type and instructions, SEP, one MASK plus option text per option, SEP, state, SEP.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QKind {
    Choice,
    Score,
    Noul,
}

impl QKind {
    pub fn as_str(self) -> &'static str {
        match self {
            QKind::Choice => "choice",
            QKind::Score => "score",
            QKind::Noul => "noul",
        }
    }

    pub fn index(self) -> usize {
        match self {
            QKind::Choice => 0,
            QKind::Score => 1,
            QKind::Noul => 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Question {
    pub kind: QKind,
    pub instructions: String,
    pub choice_labels: Vec<(String, Option<String>)>,
    pub score_levels: Vec<String>,
    pub noul_false: Option<String>,
    pub noul_true: Option<String>,
}

pub trait Tok {
    fn encode(&self, text: &str) -> Vec<u32>;
    fn cls(&self) -> u32;
    fn sep(&self) -> u32;
    fn mask(&self) -> u32;
    fn mask_token(&self) -> &str;
}

pub fn temp_bucket(kind: QKind, k: usize) -> String {
    let size = if k <= 2 {
        "2"
    } else if k <= 5 {
        "3-5"
    } else if k <= 10 {
        "6-10"
    } else {
        "11+"
    };
    format!("{}:{size}", kind.as_str())
}

pub fn render_options(q: &Question) -> Vec<String> {
    match q.kind {
        QKind::Choice => q
            .choice_labels
            .iter()
            .map(|(k, v)| match v {
                Some(text) if !text.is_empty() => format!("{k}: {text}"),
                _ => k.clone(),
            })
            .collect(),
        QKind::Score => q
            .score_levels
            .iter()
            .enumerate()
            .map(|(i, c)| format!("level {i}: {c}"))
            .collect(),
        QKind::Noul => {
            let no = q
                .noul_false
                .clone()
                .unwrap_or_else(|| "no, the statement does not hold".to_string());
            let yes = q
                .noul_true
                .clone()
                .unwrap_or_else(|| "yes, the statement holds".to_string());
            vec![format!("false: {no}"), format!("true: {yes}")]
        }
    }
}

pub fn build_sequence<T: Tok>(
    tok: &T,
    state: &str,
    q: &Question,
    max_len: usize,
    head_max_len: usize,
) -> (Vec<u32>, Vec<usize>) {
    let mask_tok = tok.mask_token();
    let opts = render_options(q);
    let ins = q.instructions.replace(mask_tok, " ");
    let head_text = format!("{} question: {ins}", q.kind.as_str());
    let mut head_ids = tok.encode(&head_text);
    let mut opt_ids: Vec<Vec<u32>> = opts
        .iter()
        .map(|opt| {
            let text = format!(" {}", opt.replace(mask_tok, " "));
            let mut ids = vec![tok.mask()];
            ids.extend(tok.encode(&text).into_iter().take(48));
            ids
        })
        .collect();
    let mut opt_budget = head_max_len.saturating_sub(opt_ids.iter().map(Vec::len).sum());
    if opt_budget < 16 {
        let per = (head_max_len.saturating_sub(16) / opt_ids.len().max(1)).max(4);
        for ids in &mut opt_ids {
            ids.truncate(per);
        }
        opt_budget = head_max_len.saturating_sub(opt_ids.iter().map(Vec::len).sum());
    }
    head_ids.truncate(opt_budget.max(8));
    let mut ids = vec![tok.cls()];
    ids.extend(head_ids);
    ids.push(tok.sep());
    let mut markers = Vec::new();
    for opt in &opt_ids {
        markers.push(ids.len());
        ids.extend(opt);
    }
    ids.push(tok.sep());
    let room = max_len.saturating_sub(ids.len().saturating_add(1));
    let state_text = state.replace(mask_tok, " ");
    let mut state_ids = tok.encode(&state_text);
    state_ids.truncate(room);
    ids.extend(state_ids);
    ids.push(tok.sep());
    ids.truncate(max_len);
    markers.retain(|m| *m < max_len && *m < ids.len());
    (ids, markers)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ByteTok;

    impl Tok for ByteTok {
        fn encode(&self, text: &str) -> Vec<u32> {
            text.bytes().map(u32::from).collect()
        }
        fn cls(&self) -> u32 {
            1
        }
        fn sep(&self) -> u32 {
            2
        }
        fn mask(&self) -> u32 {
            3
        }
        fn mask_token(&self) -> &str {
            "[MASK]"
        }
    }

    fn noul() -> Question {
        Question {
            kind: QKind::Noul,
            instructions: "Is this about billing?".to_string(),
            choice_labels: Vec::new(),
            score_levels: Vec::new(),
            noul_false: None,
            noul_true: None,
        }
    }

    #[test]
    fn noul_sequence_has_two_mask_markers() {
        let (ids, markers) = build_sequence(&ByteTok, "I was charged twice.", &noul(), 128, 64);
        assert_eq!(ids[0], 1);
        assert_eq!(markers.len(), 2);
        assert!(markers.iter().all(|m| ids[*m] == 3));
        assert!(ids.contains(&2));
        assert!(ids.len() <= 128);
        assert_eq!(temp_bucket(QKind::Noul, markers.len()), "noul:2");
    }

    #[test]
    fn long_state_stays_inside_max_len() {
        let state = "word ".repeat(400);
        let (ids, _) = build_sequence(&ByteTok, &state, &noul(), 32, 16);
        assert!(ids.len() <= 32);
        assert_eq!(*ids.last().unwrap(), 2);
    }
}

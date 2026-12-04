/// A commit as the user writes it: `origin/main~2` has the name `origin/main` and the steps `~2`.
pub(crate) struct Reference<'text> {
    pub(crate) name: &'text str,
    pub(crate) steps: &'text str,
}

impl<'text> Reference<'text> {
    /// `None` for what only Git understands, such as `main@{1}`: it can mean what the user does not expect.
    pub(crate) fn new(text: &'text str) -> Option<Self> {
        let end = text.find(['~', '^']).unwrap_or(text.len());
        let (name, steps) = text.split_at(end);
        let are_parents = steps
            .chars()
            .all(|step| matches!(step, '~' | '^') || step.is_ascii_digit());
        are_parents.then_some(Self { name, steps })
    }

    pub(crate) fn is_full_id(&self) -> bool {
        [40, 64].contains(&self.name.len())
            && self.name.chars().all(|digit| digit.is_ascii_hexdigit())
    }

    /// The branches and tags that this name can be.
    pub(crate) fn refs(&self) -> Vec<String> {
        let name = self.name;
        let meanings = if name.starts_with("refs/") {
            vec![name.to_owned()]
        } else {
            let folders = ["refs", "refs/tags", "refs/heads", "refs/remotes"];
            folders.map(|folder| format!("{folder}/{name}")).to_vec()
        };
        let kinds = ["refs/tags/", "refs/heads/", "refs/remotes/"];
        meanings
            .into_iter()
            .filter(|full| kinds.iter().any(|kind| full.starts_with(kind)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_can_be_a_branch_or_a_tag() {
        let refs = |text: &str| Reference::new(text).unwrap().refs();
        assert_eq!(refs("a"), ["refs/tags/a", "refs/heads/a", "refs/remotes/a"]);
        assert!(refs("heads/a").contains(&"refs/heads/a".to_owned()));
        assert_eq!(refs("refs/heads/a"), ["refs/heads/a"]);
        for other in ["refs/stash", "refs/notes/commits", "refs/bisect/bad"] {
            assert!(refs(other).is_empty(), "{other}");
        }
    }

    #[test]
    fn a_full_id_has_every_digit() {
        let is_id = |text: &str| Reference::new(text).unwrap().is_full_id();
        for length in [40, 64] {
            assert!(is_id(&"aF09".repeat(length / 4)));
        }
        for text in [
            "",
            "aF09",
            &"a".repeat(39),
            &"a".repeat(41),
            &"g".repeat(40),
        ] {
            assert!(!is_id(text), "{text}");
        }
    }

    #[test]
    fn a_reference_has_a_name_and_steps() {
        for (text, name, steps) in [
            ("origin/main", "origin/main", ""),
            ("main~2^1", "main", "~2^1"),
            ("me@work", "me@work", ""),
            ("HEAD^", "HEAD", "^"),
        ] {
            let reference = Reference::new(text).unwrap();
            assert_eq!((reference.name, reference.steps), (name, steps));
        }
        for text in [
            "main^{/text}",
            "main^@",
            "main^!",
            "main^-",
            "main~1@{1}",
            "main~1:a.rs",
        ] {
            assert!(Reference::new(text).is_none(), "{text}");
        }
    }
}

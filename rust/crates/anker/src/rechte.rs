//! Rights as the platform measures them, and the rules R-ROOT and R-DIENST (section 3.2).

/// What kind of account a name is. The platform knows it (uid 0, SYSTEM, the group Administrators, the person at the
/// keyboard); the core only asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KontoArt {
    /// root, SYSTEM or the group Administrators.
    Root,
    /// The person (the logged-in account of the human).
    Person,
    /// Any other account, for instance the service account or the account of the orchestrator.
    Andere,
}

/// The platform's view of accounts.
pub trait Konten {
    /// The kind of the account `name`.
    fn art(&self, name: &str) -> KontoArt;

    /// The account `name` is free for a role of the root file (`anker_konto`, `orchestrator_konto`, section 3.1): it
    /// exists and is another account. This question is not the one of the rights: there an unclear account counts as
    /// another account (the stricter choice), here it is not free (fail closed).
    fn frei(&self, name: &str) -> bool {
        self.art(name) == KontoArt::Andere
    }
}

/// The measured rights of one path. Accounts are named as the platform names them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rechte {
    /// The owner.
    pub besitzer: String,
    /// Every account that can write the path.
    pub schreibbar: Vec<String>,
    /// Every account that can read the path.
    pub lesbar: Vec<String>,
    /// The path itself is a link (or a reparse point).
    pub verweis: bool,
    /// Every ancestor up to the root is a folder, no link, owned by root and writable by nobody else.
    pub vorfahren_ok: bool,
}

/// Rule R-ROOT: owner root, only root writes, no link, every ancestor alike.
#[must_use]
pub fn root_eigen(r: &Rechte, konten: &dyn Konten) -> bool {
    let root = |k: &String| konten.art(k) == KontoArt::Root;
    root(&r.besitzer) && r.schreibbar.iter().all(root) && !r.verweis && r.vorfahren_ok
}

/// Rule R-DIENST: owner the service account, only it reads and writes, no link, ancestors after R-ROOT.
#[must_use]
pub fn dienst_eigen(r: &Rechte, konto: &str) -> bool {
    let eigen = |k: &String| k == konto;
    r.besitzer == konto
        && r.lesbar.iter().all(eigen)
        && r.schreibbar.iter().all(eigen)
        && !r.verweis
        && r.vorfahren_ok
}

/// The rule of the chain of the service (section 3.2): owner the service account, only it writes, no link, ancestors after
/// R-ROOT; any account may read.
#[must_use]
pub fn dienst_schreibt(r: &Rechte, konto: &str) -> bool {
    r.besitzer == konto && r.schreibbar.iter().all(|k| k == konto) && !r.verweis && r.vorfahren_ok
}

#[cfg(test)]
mod tests {
    use super::{Konten, KontoArt, Rechte, dienst_eigen, dienst_schreibt, root_eigen};

    struct K;
    impl Konten for K {
        fn art(&self, name: &str) -> KontoArt {
            match name {
                "root" => KontoArt::Root,
                "person" => KontoArt::Person,
                _ => KontoArt::Andere,
            }
        }
    }

    fn r(besitzer: &str, schreibbar: &[&str], lesbar: &[&str]) -> Rechte {
        Rechte {
            besitzer: besitzer.into(),
            schreibbar: schreibbar.iter().map(|s| (*s).to_owned()).collect(),
            lesbar: lesbar.iter().map(|s| (*s).to_owned()).collect(),
            verweis: false,
            vorfahren_ok: true,
        }
    }

    #[test]
    fn root_rule() {
        assert!(root_eigen(&r("root", &["root"], &["person"]), &K));
        assert!(!root_eigen(&r("person", &["root"], &[]), &K));
        assert!(!root_eigen(&r("root", &["root", "dienst"], &[]), &K));
        assert!(!root_eigen(
            &Rechte {
                verweis: true,
                ..r("root", &[], &[])
            },
            &K
        ));
        assert!(!root_eigen(
            &Rechte {
                vorfahren_ok: false,
                ..r("root", &[], &[])
            },
            &K
        ));
    }

    #[test]
    fn service_rule() {
        assert!(dienst_eigen(&r("anker", &["anker"], &["anker"]), "anker"));
        assert!(!dienst_eigen(&r("root", &["anker"], &["anker"]), "anker"));
        assert!(!dienst_eigen(
            &r("anker", &["anker"], &["anker", "person"]),
            "anker"
        ));
        assert!(!dienst_eigen(
            &r("anker", &["anker", "person"], &["anker"]),
            "anker"
        ));
        assert!(!dienst_eigen(
            &Rechte {
                verweis: true,
                ..r("anker", &[], &[])
            },
            "anker"
        ));
        assert!(!dienst_eigen(
            &Rechte {
                vorfahren_ok: false,
                ..r("anker", &[], &[])
            },
            "anker"
        ));
    }

    #[test]
    fn chain_rule() {
        assert!(dienst_schreibt(
            &r("anker", &["anker"], &["anker", "alle"]),
            "anker"
        ));
        assert!(!dienst_schreibt(&r("root", &["anker"], &[]), "anker"));
        assert!(!dienst_schreibt(
            &r("anker", &["anker", "person"], &[]),
            "anker"
        ));
        assert!(!dienst_schreibt(
            &Rechte {
                verweis: true,
                ..r("anker", &[], &[])
            },
            "anker"
        ));
        assert!(!dienst_schreibt(
            &Rechte {
                vorfahren_ok: false,
                ..r("anker", &[], &[])
            },
            "anker"
        ));
    }
}

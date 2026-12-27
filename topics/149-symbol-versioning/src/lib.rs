//! Check a change to the default version of one strong GNU ELF symbol.
//!
//! A link records a version. A restart uses that requirement even after
//! the provider changes. Model one dependency with no interposition.
//! Run `cargo run -p symbol-versioning --example rollout`.

/// Two interfaces to the same block count operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Version {
    /// One argument. Each block holds 4,096 bytes.
    Fixed,
    /// Two arguments. The caller supplies the size of each block.
    Sized,
}

/// The versions advertised and implemented by a particular library.
///
/// The default applies when linking an ordinary unversioned reference.
/// The fields can describe a faulty release with a missing export.
#[derive(Clone, Copy, Debug)]
pub struct Library<'a> {
    /// Version chosen by the build linker.
    pub default: Version,
    /// Version nodes defined in the library.
    pub nodes: &'a [Version],
    /// Versions of the function the library actually exports.
    pub exports: &'a [Version],
}

/// A client keeps both its compiled calling convention and its link requirement.
#[derive(Clone, Copy, Debug)]
pub struct Client {
    signature: Version,
    required: Version,
}

/// A failed compatibility check. Only the first two come from the loader.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
    /// The versioned provider lacks a required strong version node.
    MissingVersion,
    /// The node exists but the required function is absent.
    MissingExport,
    /// The caller's declaration disagrees with the interface it linked to.
    WrongSignature,
}

impl Library<'_> {
    /// Link an object that references the bare name. The linker cannot inspect
    /// the C prototype. Supply it here for a separate compatibility check.
    pub fn link(&self, signature: Version) -> Result<Client, Failure> {
        self.resolve(self.default)?;
        Ok(Client {
            signature,
            required: self.default,
        })
    }

    fn resolve(&self, version: Version) -> Result<(), Failure> {
        if !self.nodes.contains(&version) {
            return Err(Failure::MissingVersion);
        }
        if !self.exports.contains(&version) {
            return Err(Failure::MissingExport);
        }
        Ok(())
    }
}

impl Client {
    /// Check the binding and the caller's signature before executing a call.
    /// Check actual return values separately with the native example.
    ///
    /// ```
    /// use symbol_versioning::{Failure, Library, Version::*};
    /// let dual = Library { default: Sized, nodes: &[Fixed, Sized], exports: &[Fixed, Sized] };
    /// let rebuilt = dual.link(Fixed).unwrap();
    /// assert_eq!(rebuilt.check(&dual), Err(Failure::WrongSignature));
    /// ```
    pub fn check(&self, runtime: &Library<'_>) -> Result<Version, Failure> {
        runtime.resolve(self.required)?;
        if self.signature != self.required {
            return Err(Failure::WrongSignature);
        }
        Ok(self.required)
    }
}

#[cfg(test)]
mod tests {
    use super::{Failure::*, Library, Version::*};

    const OLD: Library<'static> = Library {
        default: Fixed,
        nodes: &[Fixed],
        exports: &[Fixed],
    };
    const DUAL: Library<'static> = Library {
        default: Sized,
        nodes: &[Fixed, Sized],
        exports: &[Fixed, Sized],
    };

    #[test]
    fn four_launches_and_a_relink() {
        let shipped = OLD.link(Fixed).unwrap();
        let new = DUAL.link(Sized).unwrap();
        let stale = DUAL.link(Fixed).unwrap();
        assert_eq!(shipped.check(&OLD), Ok(Fixed));
        assert_eq!(shipped.check(&DUAL), Ok(Fixed));
        assert_eq!(new.check(&OLD), Err(MissingVersion));
        assert_eq!(new.check(&DUAL), Ok(Sized));
        assert_eq!(stale.check(&OLD), Err(MissingVersion));
        assert_eq!(stale.check(&DUAL), Err(WrongSignature));
    }

    #[test]
    fn a_node_alone_cannot_answer_a_call() {
        let partial = Library {
            exports: &[Fixed],
            ..DUAL
        };
        assert_eq!(
            DUAL.link(Sized).unwrap().check(&partial),
            Err(MissingExport)
        );
        assert_eq!(partial.link(Sized).unwrap_err(), MissingExport);
    }

    #[test]
    fn restart_keeps_the_version_even_if_the_default_changes_back() {
        let reverted = Library {
            default: Fixed,
            ..DUAL
        };
        assert_eq!(DUAL.link(Sized).unwrap().check(&reverted), Ok(Sized));
        assert_eq!(reverted.link(Fixed).unwrap().check(&DUAL), Ok(Fixed));
    }
}

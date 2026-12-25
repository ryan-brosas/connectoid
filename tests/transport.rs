use connectoid::transport::{clean_path, digest};
use std::path::Path;
#[test]
fn explicit_absolute_parent_only() {
    for path in ["/", "", "relative", "/x/../other", "/x/\n"] {
        assert!(!clean_path(Path::new(path)));
    }
    assert!(clean_path(Path::new("/srv/my project")));
    assert_ne!(digest(b"required"), digest(b"different"));
}

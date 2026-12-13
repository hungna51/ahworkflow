//! E-30 (docs/specs/G5-khung-plugin-tro-ly/g5a-tests.md): the real `WinStore` sets, reads
//! and deletes one entry in Windows Credential Manager under a name only this test uses,
//! and leaves nothing behind. Run by hand at step 9: `cargo test -- --ignored`.

use ahw_core::secrets::{SecretStore, WinStore};

const NAME: &str = "ahw-test-e30:model:probe";

#[test]
#[ignore = "touches the real Windows Credential Manager; run by hand at step 9"]
fn e30_01_win_store_round_trip_in_credential_manager() {
    let store = WinStore;
    let _ = store.delete(NAME);
    assert_eq!(store.get(NAME).unwrap(), None);

    store.set(NAME, "sk-e30-one").unwrap();
    assert_eq!(store.get(NAME).unwrap().as_deref(), Some("sk-e30-one"));
    store.set(NAME, "sk-e30-two").unwrap();
    assert_eq!(store.get(NAME).unwrap().as_deref(), Some("sk-e30-two"));

    assert!(store.delete(NAME).unwrap());
    assert!(!store.delete(NAME).unwrap());
    assert_eq!(store.get(NAME).unwrap(), None);
}

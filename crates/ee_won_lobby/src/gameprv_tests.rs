use super::LoginPage;

#[test]
fn login_panel_indices_are_stable_and_invalid_requests_are_ignored() {
    use LoginPage::*;
    assert_eq!(LoginPage::default(), Announcements);
    for (index, page) in [Announcements, CreateAccount, LostPassword, LostUsername].into_iter().enumerate() {
        assert_eq!(LoginPage::from_index(index as i32), Some(page));
    }
    assert_eq!(LoginPage::from_index(-1), None);
    assert_eq!(LoginPage::from_index(4), None);
}

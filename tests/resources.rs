#[test]
fn embedded_icons_and_manifest() {
    assert_eq!(&bull::LOGO[..4], &[0, 0, 1, 0]);
    assert!(include_str!("../resources/bull.manifest").contains("PerMonitorV2"));
    assert_eq!(bull::engines().len(), 8);
}

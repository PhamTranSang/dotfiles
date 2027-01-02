use super::{find_name, parse};

#[test]
fn reads_the_use_of_a_client() {
    let text = "pos:\t0\ndrm-driver:\ti915\ndrm-client-id:\t20\n\
                    drm-pdev:\t0000:00:02.0\ndrm-total-system0:\t900 KiB\n\
                    drm-resident-system0:\t8 KiB\ndrm-resident-stolen-system0:\t0\n\
                    drm-engine-render:\t500 ns\ndrm-engine-video:\t800 ns\n\
                    drm-engine-capacity-video:\t2\n";
    let usage = parse(text).unwrap();
    assert_eq!(usage.client, ("0000:00:02.0".into(), 20));
    assert_eq!(usage.memory, 8192);
    assert_eq!(usage.engines["render"], 500);
    assert_eq!(usage.engines["video"], 400);
    assert!(parse("drm-client-id:\t20\n").is_none());
    assert!(parse("pos:\t0\n").is_none());
}

#[test]
fn finds_the_name_on_the_box() {
    let list = "# ids\n1002  Advanced Micro\n\t4c8b  Wrong\n8086  Intel Corporation\n\
                    \t4c8a  Other\n\t4c8b  RocketLake-S GT1 [UHD Graphics 730]\n\
                    \t\t1849 4c8b  Board\n\t4c8c  Plain\nffff  Last\n\t4c8d  No\n";
    let name = |device| find_name(list, "8086", device);
    assert_eq!(name("4c8b").as_deref(), Some("Intel UHD Graphics 730"));
    assert_eq!(name("4c8c").as_deref(), Some("Intel Plain"));
    assert_eq!(name("4c8d"), None);
}

use super::{Data, Outcome, Section, Services, TRANSIENT, installed, judge, parse};

#[test]
fn reads_services() {
    let text = "Id=docker.service\nDescription=Docker = Engine\nLoadState=loaded\n\
                    ActiveState=active\nSubState=running\nMainPID=42\nMemoryCurrent=2048\n\
                    UnitFileState=enabled\nCanStart=yes\nCanStop=yes\n\n\
                    Id=gone.service\nLoadState=not-found\n\n\
                    Id=greetd.service\nLoadState=loaded\nActiveState=active\nSubState=running\n\n\
                    Id=backup.service\nLoadState=loaded\nActiveState=failed\nSubState=failed\n\
                    MainPID=0\nMemoryCurrent=[not set]\nUnitFileState=static\n";
    let found = parse(Section::System, text);
    let names: Vec<&str> = found.iter().map(|(_, data)| data.name.as_str()).collect();
    assert_eq!(names, ["docker", "greetd", "backup"]);
    let docker = &found[0].1;
    assert_eq!(docker.command, "Docker = Engine");
    assert_eq!((docker.pid, docker.memory), (Some(42), 2048));
    assert_eq!((docker.state, docker.starts), ("Running", "Automatic"));
    assert!(docker.protected.is_none());
    assert!(found[1].1.protected.is_some());
    let backup = &found[2].1;
    assert_eq!((backup.pid, backup.memory), (None, 0));
    assert_eq!((backup.state, backup.starts), ("Failed", "When needed"));
}

#[test]
fn finds_what_can_be_started() {
    let text = r#"[{"unit_file":"a.service","state":"disabled","preset":null},
            {"unit_file":"b@.service","state":"disabled","preset":null},
            {"unit_file":"c.service","state":"static","preset":null},
            {"unit_file":"d.service","state":"alias","preset":null}]"#;
    assert_eq!(installed(text), ["a.service", "c.service"]);
    assert!(installed("").is_empty());
}

#[test]
fn remembers_stopped_services() {
    let row = |name: &str, starts| {
        let data = Data {
            name: name.into(),
            state: "Running",
            pid: Some(7),
            starts,
            ..Data::default()
        };
        ((Section::Session, name.to_owned()), data)
    };
    let mut services = Services::default();
    services.merge(vec![row("a", "When needed"), row("b", TRANSIENT)]);
    services.merge(vec![row("c", "Manual")]);
    let of = |name: &str| services.known.get(&(Section::Session, name.to_owned()));
    assert_eq!(
        of("a").map(|data| (data.state, data.pid)),
        Some(("Stopped", None))
    );
    assert!(of("b").is_none());
    assert_eq!(of("c").map(|data| data.state), Some("Running"));
}

#[test]
fn understands_sudo() {
    let of = |text: &str| judge((false, text.into()));
    assert_eq!(of("sudo: a password is required\n"), Outcome::NeedsPassword);
    let wrong = "Sorry, try again.\nsudo: no password was provided\n\
                     sudo: 1 incorrect password attempt\n";
    assert_eq!(of(wrong), Outcome::WrongPassword);
    let failed = "Job for a.service failed.\nSee more.\n";
    assert_eq!(
        of(failed),
        Outcome::Failed("Job for a.service failed.".into())
    );
    assert_eq!(judge((true, String::new())), Outcome::Done(None));
}

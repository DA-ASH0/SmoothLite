//! Read destinations only. A Shell link is data, never a launch command.
use super::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

#[derive(Clone, PartialEq, Eq)]
pub struct Destination(String);

impl Destination {
    pub fn local(path: &str) -> Option<Self> {
        document(path).then(|| Self(path.into()))
    }

    pub fn local_path(&self) -> Option<&str> {
        (!self.0.starts_with("https://")).then_some(&self.0)
    }

    pub fn label(&self) -> String {
        let name = self.0.rsplit(['/', '\\']).next().unwrap_or_default();
        if self.local_path().is_some() {
            name.into()
        } else {
            format!("View only · {}", name.replace("%20", " "))
        }
    }

    pub fn same(&self, other: &Self) -> bool {
        self == other || (self.local_path().is_some() && self.0.eq_ignore_ascii_case(&other.0))
    }

    pub fn cloud(url: &str) -> Option<Self> {
        // Deliberately narrow direct paths. No sharing tokens, ports, credentials,
        // nested escapes, redirects encoded in a query or Office command delimiters.
        let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
        let tenant = host.strip_suffix(".sharepoint.com").is_some_and(|t| {
            (1..=63).contains(&t.len()) && !t.starts_with('-') && !t.ends_with('-')
                && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        });
        if !(tenant || host == "d.docs.live.net") || path.contains(' ') || url.len() > 2000 || !workbook(path) {
            return None;
        }
        for part in path.split('/') {
            let plain = part.replace("%20", " ");
            if plain.is_empty() || plain.starts_with(' ') || plain.ends_with(['.', ' '])
                || !plain.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_. ()".contains(&b)) {
                return None;
            }
        }
        Some(Self(url.into()))
    }

    fn view_uri(&self) -> Option<String> {
        Self::cloud(&self.0).map(|d| format!("ms-excel:ofv|u|{}", d.0))
    }

    pub fn open(&self) -> bool {
        self.dispatch(crate::util::open)
    }

    fn dispatch(&self, launch: impl FnOnce(&str) -> bool) -> bool {
        if let Some(path) = self.local_path() {
            document(path) && Path::new(path).is_file() && launch(path)
        } else {
            self.view_uri().is_some_and(|uri| launch(&uri))
        }
    }
}

fn workbook(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.ends_with(['/', '\\']) && ["xlsx", "xls", "xlsb", "xlsm"].iter().any(|e| ext.eq_ignore_ascii_case(e))
    })
}

fn excel_link(registered: &str, target: &str, args: &str) -> Option<Destination> {
    if args.len() > 32767 || !Path::new(registered).is_absolute() || registered.as_bytes().get(1) != Some(&b':')
        || !registered.to_ascii_lowercase().ends_with(r"\excel.exe") || !registered.eq_ignore_ascii_case(target) {
        return None;
    }
    let operand = match args.strip_prefix('"') {
        Some(rest) => rest.strip_suffix('"')?,
        None if args.chars().any(char::is_whitespace) => return None,
        None => args,
    };
    if operand.contains('"') || !workbook(operand) {
        return None;
    }
    Destination::local(operand).or_else(|| Destination::cloud(operand))
}

fn entry(items: &Common::IObjectArray, n: u32, registered: &str) -> Option<Destination> {
    unsafe {
        if let Ok(link) = items.GetAt::<IShellLinkW>(n) {
            // GetArguments can silently truncate. Read the entire property instead.
            let props: IPropertyStore = link.cast().ok()?;
            let args = props.GetValue(&PKEY_Link_Arguments).ok()?.to_string();
            let mut raw = vec![0u16; 32768];
            link.GetPath(&mut raw, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
            let end = raw.iter().position(|v| *v == 0)?;
            let target = String::from_utf16(&raw[..end]).ok()?;
            return excel_link(registered, &target, &args);
        }
        let item = items.GetAt::<IShellItem>(n).ok()?;
        Destination::local(&take(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
    }
}

fn merge(files: &mut Vec<Destination>, entries: impl Iterator<Item = Destination>) {
    for entry in entries {
        if !files.iter().any(|f| f.same(&entry)) {
            files.push(entry);
        }
    }
}

pub fn destinations(id: &str, registered: &str) -> Result<Vec<Destination>> {
    let mut files = vec![];
    if id.is_empty() || id.contains([':', '\\', '/']) {
        return Ok(files);
    }
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        for kind in [ADLT_RECENT, ADLT_FREQUENT] {
            let Ok(items) = lists.GetList::<Common::IObjectArray>(kind, 32) else { continue };
            let count = items.GetCount().unwrap_or(0).min(32);
            merge(&mut files, (0..count).filter_map(|n| entry(&items, n, registered)));
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    const EXCEL: &str = r"C:\Demo\EXCEL.EXE";
    const URL: &str = "https://sample-my.sharepoint.com/Docs/July%20plan.xlsx";

    #[test]
    fn in_memory_shell_link_preserves_the_entire_argument_property() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            {
                let objects: Common::IObjectCollection = CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER).unwrap();
                let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                let exe = std::env::temp_dir().join("SmoothLite-Fixtures").join("EXCEL.EXE");
                let path = exe.to_str().unwrap();
                link.SetPath(&HSTRING::from(path)).unwrap();
                link.SetArguments(&HSTRING::from(format!("\"{URL}\""))).unwrap();
                objects.AddObject(&link).unwrap();
                assert_eq!(entry(&objects, 0, path).unwrap().label(), "View only · July plan.xlsx");
                let extra: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                extra.SetPath(&HSTRING::from(path)).unwrap();
                extra.SetArguments(&HSTRING::from(format!("\"{URL}\"{} /x", " ".repeat(1100)))).unwrap();
                objects.AddObject(&extra).unwrap();
                assert!(entry(&objects, 1, path).is_none());
            }
            CoUninitialize();
        }
    }

    #[test]
    fn only_a_reconstructed_view_uri_reaches_the_launcher() {
        let d = excel_link(EXCEL, r"C:\Demo\excel.exe", &format!("\"{URL}\"")).unwrap();
        assert_eq!(d.label(), "View only · July plan.xlsx");
        assert!(d.local_path().is_none());
        assert!(!d.dispatch(|uri| {
            assert_eq!(uri, format!("ms-excel:ofv|u|{URL}"));
            false
        }));
        assert!(excel_link(EXCEL, EXCEL, "https://d.docs.live.net/abc/Budget.XLSX").is_some());
        assert!(excel_link(EXCEL, EXCEL, r#""C:\Demo\July plan.xlsb""#).unwrap().local_path().is_some());
    }

    #[test]
    fn reject_other_programs_ambiguous_arguments_and_encoded_commands() {
        for target in [r"D:\Other\EXCEL.EXE", "excel.exe", ""] {
            assert!(excel_link(EXCEL, target, URL).is_none());
        }
        assert!(excel_link(r"C:\Demo\other.exe", r"C:\Demo\other.exe", URL).is_none());
        for arg in [r#""C:\Demo\Plan.xlsx" /x"#, r#"C:\Plan.xlsx D:\Other.xlsx"#, r#"C:\Demo\..\Plan.xlsx"#,
            r"\\server\share\a.xlsx", r"C:\Demo\file.xlsx:stream.xlsx", r"C:\Demo\Book.xlsx.lnk", "/r https://d.docs.live.net/a.xlsx",
            "https://sample.sharepoint.com/Plan.xlsx?token=a.xlsx", "http://d.docs.live.net/a.xlsx",
            "https://sample.sharepoint.com.attacker.invalid/a.xlsx", "https://user@sample.sharepoint.com/a.xlsx",
            "https://d.docs.live.net:443/a.xlsx", "https://d.docs.live.net/a.xlsx|u|other.xlsx",
            "https://d.docs.live.net/%7Cu%7Ca.xlsx", "https://d.docs.live.net/a%252Fb.xlsx",
            "https://d.docs.live.net/../a.xlsx", "https://d.docs.live.net/a#b.xlsx",
            "https://d.docs.live.net/a\nb.xlsx", "https://d.docs.live.net/a\0b.xlsx", "https://d.docs.live.net/a.exe"] {
            assert!(excel_link(EXCEL, EXCEL, arg).is_none());
        }
    }

    #[test]
    fn recent_precedes_frequent_without_collapsing_distinct_folders() {
        let mut files = vec![];
        let local = |p| Destination::local(p).unwrap();
        merge(&mut files, [local(r"C:\Demo\A.xlsx"), Destination::cloud(URL).unwrap()].into_iter());
        merge(&mut files, [Destination::cloud(URL).unwrap(), local(r"C:\demo\a.xlsx"), local(r"C:\Other\A.xlsx")].into_iter());
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].local_path(), Some(r"C:\Demo\A.xlsx"));
        assert!(files[1].local_path().is_none());
        assert_eq!(files[2].local_path(), Some(r"C:\Other\A.xlsx"));
    }
}

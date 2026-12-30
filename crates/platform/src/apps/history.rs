//! Read destinations only. A Shell link is data, never a launch command.
use super::*;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;

#[derive(Clone, PartialEq, Eq)]
pub struct Destination(String, Origin);

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Origin {
    #[default]
    Local,
    Recent,
    Frequent,
    Both,
}

impl Destination {
    pub fn local(path: &str) -> Option<Self> {
        document(path).then(|| Self(path.into(), Origin::Local))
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
        self.0 == other.0 || (self.local_path().is_some() && self.0.eq_ignore_ascii_case(&other.0))
    }

    pub fn origin(&self) -> Origin { self.1 }

    pub fn from_list(mut self, origin: Origin) -> Self {
        self.1 = origin;
        self
    }

    pub fn extension(&self) -> &str {
        self.0.rsplit_once('.').map_or("", |(_, ext)| ext)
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
        Some(Self(url.into(), Origin::Local))
    }

    fn view_uri(&self) -> Option<String> {
        Self::cloud(&self.0).map(|d| format!("ms-excel:ofv|u|{}", d.0))
    }

    pub fn open(&self) -> bool {
        self.dispatch(crate::util::open)
    }

    fn dispatch(&self, launch: impl FnOnce(&str) -> bool) -> bool {
        if let Some(path) = self.local_path() {
            document(path) && local_drive(path) && Path::new(path).is_file() && launch(path)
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

// No Resolve, command execution or fallback to a truncated argument buffer.
pub(super) fn link_document(link: &IShellLinkW, registered: &str) -> Option<Destination> {
    use windows::Win32::System::Variant::{VT_EMPTY, VT_LPWSTR};
    unsafe {
        let props: IPropertyStore = link.cast().ok()?;
        let value = props.GetValue(&PKEY_Link_Arguments).ok()?;
        let field = &value.Anonymous.Anonymous;
        let args = match field.vt {
            VT_EMPTY => String::new(),
            VT_LPWSTR if !field.Anonymous.pwszVal.is_null() => field.Anonymous.pwszVal.to_string().ok()?,
            _ => return None,
        };
        let mut raw = vec![0u16; 32768];
        link.GetPath(&mut raw, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32).ok()?;
        let end = raw.iter().position(|v| *v == 0)?;
        if end == raw.len() - 1 { return None; }
        let target = String::from_utf16(&raw[..end]).ok()?;
        if args.is_empty() { Destination::local(&target) } else { excel_link(registered, &target, &args) }
    }
}

fn entry(items: &Common::IObjectArray, n: u32, registered: &str) -> Option<Destination> {
    unsafe {
        if let Ok(link) = items.GetAt::<IShellLinkW>(n) {
            return link_document(&link, registered);
        }
        let item = items.GetAt::<IShellItem>(n).ok()?;
        Destination::local(&take(item.GetDisplayName(SIGDN_FILESYSPATH).ok()?))
    }
}

#[derive(Default)]
struct Lists {
    files: Vec<Destination>,
    index: std::collections::HashMap<String, usize>,
}

impl Lists {
    fn merge(&mut self, origin: Origin, entries: impl Iterator<Item = Destination>) {
        for entry in entries {
            let key = entry.local_path().map_or_else(|| entry.0.clone(), str::to_ascii_lowercase);
            if let Some(&i) = self.index.get(&key) {
                if self.files[i].1 != origin { self.files[i].1 = Origin::Both; }
            } else {
                self.index.insert(key, self.files.len());
                self.files.push(entry.from_list(origin));
            }
        }
    }
}

pub fn destinations(id: &str, registered: &str) -> Result<Vec<Destination>> {
    let mut data = Lists::default();
    if id.is_empty() || id.contains([':', '\\', '/']) {
        return Ok(vec![]);
    }
    unsafe {
        let lists: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
        lists.SetAppID(&HSTRING::from(id))?;
        for (kind, origin) in [(ADLT_RECENT, Origin::Recent), (ADLT_FREQUENT, Origin::Frequent)] {
            let Ok(items) = lists.GetList::<Common::IObjectArray>(kind, 0) else { continue };
            let count = items.GetCount().unwrap_or(0);
            data.merge(origin, (0..count).filter_map(|n| entry(&items, n, registered))
                .filter(|doc| doc.local_path().is_none_or(local_drive)));
        }
    }
    Ok(data.files)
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
                let direct: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                direct.SetPath(&HSTRING::from(exe.with_file_name("Report.pdf").as_os_str())).unwrap();
                assert_eq!(link_document(&direct, "").unwrap().label(), "Report.pdf");
                direct.SetArguments(w!("/open")).unwrap();
                assert!(link_document(&direct, "").is_none());
                assert!(link_document(&link, "").is_none());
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
        let mut lists = Lists::default();
        let local = |p| Destination::local(p).unwrap();
        lists.merge(Origin::Recent, [local(r"C:\Demo\A.xlsx"), Destination::cloud(URL).unwrap()].into_iter());
        lists.merge(Origin::Frequent, [Destination::cloud(URL).unwrap(), local(r"C:\demo\a.xlsx"), local(r"C:\Other\A.xlsx")].into_iter());
        let files = lists.files;
        assert!(files[0].origin() == Origin::Both && files[1].origin() == Origin::Both && files[2].origin() == Origin::Frequent);
        assert_eq!(files.len(), 3);
        assert_eq!(files[0].local_path(), Some(r"C:\Demo\A.xlsx"));
        assert!(files[1].local_path().is_none());
        assert_eq!(files[2].local_path(), Some(r"C:\Other\A.xlsx"));
    }
}

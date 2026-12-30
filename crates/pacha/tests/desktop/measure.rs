use std::collections::BTreeMap;
use std::fs;

pub(crate) type Threads = BTreeMap<String, u64>;

fn ticks(stat: &str) -> u64 {
    let fields = stat.rsplit(") ").next().unwrap_or_default();
    let fields = fields.split(' ').skip(11).take(2);
    fields.filter_map(|field| field.parse::<u64>().ok()).sum()
}

pub(crate) fn processor(pid: u32) -> u64 {
    ticks(&fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default())
}

pub(crate) fn threads(pid: u32) -> Threads {
    let mut found = Threads::new();
    let tasks = fs::read_dir(format!("/proc/{pid}/task")).into_iter();
    for task in tasks.flatten().flatten() {
        let read = |name| fs::read_to_string(task.path().join(name)).unwrap_or_default();
        let name = read("comm");
        let name = name
            .trim()
            .trim_end_matches(|end: char| end.is_ascii_digit());
        let family = name.trim_end_matches(['-', ':']).to_owned();
        *found.entry(family).or_default() += ticks(&read("stat"));
    }
    found
}

pub(crate) fn private_memory(pid: u32) -> u64 {
    let status = fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let line = status.lines().find(|line| line.starts_with("RssAnon:"));
    let size = line.and_then(|line| line.split_whitespace().nth(1));
    size.and_then(|size| size.parse().ok()).unwrap_or_default()
}

pub(crate) fn japanese_font(pid: u32) -> Option<u64> {
    let maps = fs::read_to_string(format!("/proc/{pid}/smaps")).unwrap_or_default();
    let mut read = None;
    let mut inside = false;
    for line in maps.lines() {
        let first = line.split(' ').next().unwrap_or_default();
        if !first.ends_with(':') {
            inside = line.contains("CJK") || line.contains(".ttc");
        } else if inside && first == "Rss:" {
            let size = line.split_whitespace().nth(1);
            *read.get_or_insert(0) += size.and_then(|size| size.parse::<u64>().ok())?;
        }
    }
    read
}

pub(crate) fn children(pid: u32) -> Vec<u32> {
    let children = fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"));
    let children = children.unwrap_or_default();
    let children = children.split_whitespace();
    children.filter_map(|child| child.parse().ok()).collect()
}

pub(crate) fn name_of(pid: u32) -> String {
    let name = fs::read_to_string(format!("/proc/{pid}/comm"));
    name.unwrap_or_default().trim().to_owned()
}

pub(crate) fn spent_since(before: &Threads, pid: u32) -> Threads {
    let mut now = threads(pid);
    for (name, spent) in &mut now {
        *spent -= before.get(name).copied().unwrap_or_default().min(*spent);
    }
    now.retain(|_, spent| *spent > 0);
    now
}

use super::linked::{mounted, plain};
use super::places::hidden;
use std::fs;
use std::path::Path;

pub(super) const VARIABLE: &str = "SHARED_GIT";
pub(super) const LAY: &str = r#"lay() {
  cd "$1" || return
  mkdir -p packed-refs.new/never
  for each in HEAD hooks info modules shallow; do
    [ -e "$each" ] || [ ! -e "live/$each" ] || ln -s "live/$each" "$each"
  done
  for each in config packed-refs; do
    cmp -s "live/$each" ".seen-$each" && continue
    cp "live/$each" ".kept-$$" && cp ".kept-$$" ".next-$$" || continue
    [ "$each" != config ] || printf '\n[gc]\n\tauto = 0\n' >> ".next-$$"
    mv -f ".next-$$" "$each" && mv -f ".kept-$$" ".seen-$each"
  done
}
[ -z "$SHARED_GIT" ] || printf '%s\n' "$SHARED_GIT" | while IFS= read -r each; do (lay "$each") 2>/dev/null; done
"#;
const LIVE: &str = "live";
const LOGS: &str = "logs";
const WRITTEN: [&str; 5] = ["objects", "refs", LOGS, "reftable", "lfs"];
const ALTERNATES: &str = "objects/info";

pub(super) fn repository(common: &Path) -> Result<Vec<String>, String> {
    let _ = fs::create_dir(common.join(LOGS));
    let live = mounted(common, &common.join(LIVE), true)?;
    let mut mounts = vec![hidden(&common.to_string_lossy())?, live];
    for name in WRITTEN {
        let folder = common.join(name);
        if folder.is_dir() && plain(&folder) {
            mounts.push(mounted(&folder, &folder, false)?);
        }
    }
    let alternates = common.join(ALTERNATES);
    if plain(&alternates) {
        mounts.push(mounted(&alternates, &alternates, true)?);
    }
    Ok(mounts)
}

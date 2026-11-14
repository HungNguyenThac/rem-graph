//! The small project the semantic explore tests share: a cache-pruning
//! function whose name shares no word with the question, its caller, and two
//! unrelated files.

use std::fs;
use std::path::Path;

pub const QUESTION: &str = "drop entries past their deadline";

pub fn write_project(root: &Path) {
    let files = [
        (
            "src/cache.ts",
            "export function pruneLru(list: Item[], now: number) {\n  // keep what has not expired yet\n  return list.filter((e) => e.deadline > now);\n}\n",
        ),
        (
            "src/tick.ts",
            "import { pruneLru } from './cache';\nexport function tick(items: Item[]) {\n  return pruneLru(items, Date.now());\n}\n",
        ),
        (
            "src/user.ts",
            "export function loadUser(id: string) {\n  return db.find(id);\n}\n",
        ),
        (
            "src/router.ts",
            "export function route(path: string) {\n  return handlers[path];\n}\n",
        ),
    ];
    for (path, text) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

//! Hypothesis-style native property testing choice stream (`BmTape`),
//! closure-free ShortLex shrinking (`ShrinkCursor`), and fail-closed `bt1_`
//! replay tokens for Bitmunk (`bm-core`).

#[cfg(test)]
use std::cell::RefCell;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::{OnceLock, RwLock};
use std::time::{Duration, Instant};

use crate::types_rt::{bm_bytes_from_raw, BmBytes, BmStr, BmUuid};

const MAX_TAPE_LEN: usize = 4096;
const MAX_SHRINK_EVALS: usize = 1000;
const MAX_SHRINK_PASSES: usize = 4;
const DEFAULT_PROP_ITERS: u64 = 100;
const PRINTABLE_ASCII: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 _-.,:/!@#$%&*()+=[]{}";

#[derive(Clone, Debug)]
struct PropConfig {
    seed_start: u64,
    seed_count: u64,
    explicit_seeds: bool,
    fuzz_iters: Option<u64>,
    fuzz_dur: Option<Duration>,
    replay_token: Option<String>,
    config_err: Option<String>,
}

impl Default for PropConfig {
    fn default() -> Self {
        Self {
            seed_start: 0,
            seed_count: 1,
            explicit_seeds: false,
            fuzz_iters: None,
            fuzz_dur: None,
            replay_token: None,
            config_err: None,
        }
    }
}

static PROP_CONFIG: OnceLock<RwLock<PropConfig>> = OnceLock::new();

#[cfg(test)]
thread_local! {
    static TEST_CFG_OVERRIDE: RefCell<Option<PropConfig>> = const { RefCell::new(None) };
}

fn active_config() -> PropConfig {
    #[cfg(test)]
    if let Some(cfg) = TEST_CFG_OVERRIDE.with(|c| c.borrow().clone()) {
        return cfg;
    }
    let lock = PROP_CONFIG.get_or_init(|| RwLock::new(PropConfig::default()));
    lock.read().unwrap_or_else(|e| e.into_inner()).clone()
}

fn parse_duration(raw: &str) -> Option<Duration> {
    if let Some(v) = raw.strip_suffix("ms") {
        return v.parse::<u64>().ok().filter(|n| *n > 0).map(Duration::from_millis);
    }
    if let Some(v) = raw.strip_suffix('s') {
        return v.parse::<u64>().ok().filter(|n| *n > 0).map(Duration::from_secs);
    }
    if let Some(v) = raw.strip_suffix('m') {
        return v
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .and_then(|n| n.checked_mul(60))
            .map(Duration::from_secs);
    }
    None
}

fn parse_args_slice(args: &[String]) -> PropConfig {
    let mut cfg = PropConfig::default();
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        let (flag, val_opt) = if let Some(rest) = a.strip_prefix("--seed=") {
            ("--seed", Some(rest))
        } else if let Some(rest) = a.strip_prefix("--seeds=") {
            ("--seeds", Some(rest))
        } else if let Some(rest) = a.strip_prefix("--fuzz=") {
            ("--fuzz", Some(rest))
        } else if let Some(rest) = a.strip_prefix("--replay=") {
            ("--replay", Some(rest))
        } else if matches!(a, "--seed" | "--seeds" | "--fuzz" | "--replay") {
            let v = args.get(i + 1).map(|s| s.as_str());
            i += 1;
            (a, v)
        } else {
            i += 1;
            continue;
        };
        let Some(v) = val_opt else {
            cfg.config_err = Some(format!("missing value for {flag}"));
            return cfg;
        };
        match flag {
            "--seed" => match v.parse::<u64>() {
                Ok(n) => {
                    cfg.seed_start = n;
                    cfg.explicit_seeds = false;
                }
                Err(_) => {
                    cfg.config_err = Some(format!("invalid --seed value `{v}`"));
                    return cfg;
                }
            },
            "--seeds" => {
                let Some((s, c)) = v.split_once(':') else {
                    cfg.config_err = Some(format!("invalid --seeds value `{v}` (expected START:COUNT)"));
                    return cfg;
                };
                match (s.parse::<u64>(), c.parse::<u64>()) {
                    (Ok(st), Ok(cnt)) if cnt > 0 => {
                        cfg.seed_start = st;
                        cfg.seed_count = cnt;
                        cfg.explicit_seeds = true;
                    }
                    _ => {
                        cfg.config_err = Some(format!("invalid --seeds range `{v}`"));
                        return cfg;
                    }
                }
            }
            "--fuzz" => {
                if let Some(d) = parse_duration(v) {
                    cfg.fuzz_dur = Some(d);
                    cfg.fuzz_iters = None;
                } else if let Ok(n) = v.parse::<u64>() {
                    if n == 0 {
                        cfg.config_err = Some("--fuzz count must be > 0".to_string());
                        return cfg;
                    }
                    cfg.fuzz_iters = Some(n);
                    cfg.fuzz_dur = None;
                } else {
                    cfg.config_err = Some(format!("invalid --fuzz value `{v}`"));
                    return cfg;
                }
            }
            "--replay" => {
                if let Err(e) = decode_bt1(v) {
                    cfg.config_err = Some(format!("invalid --replay token: {e}"));
                    return cfg;
                }
                cfg.replay_token = Some(v.to_string());
            }
            _ => {}
        }
        i += 1;
    }
    cfg
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for &b in bytes {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

pub fn encode_bt1(choices: &[u64]) -> String {
    let mut raw = Vec::with_capacity(9 + choices.len() * 2);
    raw.push(0x01u8);
    raw.extend_from_slice(&(choices.len() as u32).to_le_bytes());
    for &v in choices {
        let mut x = v;
        loop {
            let mut b = (x & 0x7f) as u8;
            x >>= 7;
            if x != 0 {
                b |= 0x80;
            }
            raw.push(b);
            if x == 0 {
                break;
            }
        }
    }
    let csum = fnv1a_32(&raw);
    raw.extend_from_slice(&csum.to_le_bytes());
    let mut out = String::with_capacity(4 + raw.len() * 2);
    out.push_str("bt1_");
    const HEX: &[u8] = b"0123456789abcdef";
    for b in raw {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

pub fn decode_bt1(token: &str) -> Result<Vec<u64>, String> {
    let hex = token
        .strip_prefix("bt1_")
        .ok_or_else(|| "token must start with bt1_".to_string())?;
    if hex.is_empty() || hex.len() % 2 != 0 {
        return Err("malformed hex length".to_string());
    }
    let hb = hex.as_bytes();
    let mut raw = Vec::with_capacity(hb.len() / 2);
    let mut i = 0;
    while i < hb.len() {
        let hi = (hb[i] as char).to_digit(16).ok_or_else(|| "invalid hex digit".to_string())?;
        let lo = (hb[i + 1] as char).to_digit(16).ok_or_else(|| "invalid hex digit".to_string())?;
        raw.push(((hi << 4) | lo) as u8);
        i += 2;
    }
    if raw.len() < 9 {
        return Err("token too short".to_string());
    }
    if raw[0] != 0x01 {
        return Err(format!("unsupported replay version {}", raw[0]));
    }
    let body_end = raw.len() - 4;
    let stored = u32::from_le_bytes([raw[body_end], raw[body_end + 1], raw[body_end + 2], raw[body_end + 3]]);
    let actual = fnv1a_32(&raw[..body_end]);
    if stored != actual {
        return Err("checksum mismatch".to_string());
    }
    let count = u32::from_le_bytes([raw[1], raw[2], raw[3], raw[4]]) as usize;
    if count > MAX_TAPE_LEN {
        return Err("choice count exceeds limit".to_string());
    }
    let mut choices = Vec::with_capacity(count);
    let mut pos = 5;
    for _ in 0..count {
        let mut val: u64 = 0;
        let mut shift: u32 = 0;
        loop {
            if pos >= body_end {
                return Err("truncated choice stream".to_string());
            }
            let b = raw[pos];
            pos += 1;
            if shift >= 64 || (shift == 63 && (b & 0x7f) > 1) {
                return Err("LEB128 overflow".to_string());
            }
            val |= ((b & 0x7f) as u64) << shift;
            if (b & 0x80) == 0 {
                break;
            }
            shift += 7;
        }
        choices.push(val);
    }
    if pos != body_end {
        return Err("trailing bytes in replay token".to_string());
    }
    Ok(choices)
}

#[inline]
fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TapeMode {
    Generate,
    Replay,
}

pub struct BmTape {
    mode: TapeMode,
    rng: u64,
    choices: Vec<u64>,
    cursor: usize,
    overrun: bool,
    rejected: bool,
    notes: Vec<String>,
}

impl BmTape {
    fn new_generate(seed: u64) -> Self {
        Self {
            mode: TapeMode::Generate,
            rng: seed ^ 0xd1b5_4a32_d192_ed03,
            choices: Vec::new(),
            cursor: 0,
            overrun: false,
            rejected: false,
            notes: Vec::new(),
        }
    }

    fn new_replay(choices: Vec<u64>) -> Self {
        Self {
            mode: TapeMode::Replay,
            rng: 0,
            choices,
            cursor: 0,
            overrun: false,
            rejected: false,
            notes: Vec::new(),
        }
    }

    fn draw_raw(&mut self, max_val: u64, bias_zero: bool, coin_true_pct: Option<u64>) -> u64 {
        if self.cursor >= MAX_TAPE_LEN {
            self.overrun = true;
            return 0;
        }
        match self.mode {
            TapeMode::Replay => {
                if self.cursor >= self.choices.len() {
                    self.overrun = true;
                    return 0;
                }
                let v = self.choices[self.cursor].min(max_val);
                self.cursor += 1;
                v
            }
            TapeMode::Generate => {
                let r = splitmix64(&mut self.rng);
                let v = if let Some(pct) = coin_true_pct {
                    if max_val == 0 {
                        0
                    } else if (r % 100) < pct {
                        1
                    } else {
                        0
                    }
                } else if bias_zero && (r & 1) == 0 {
                    let b = splitmix64(&mut self.rng);
                    match b % 6 {
                        0 => 0,
                        1 => max_val.min(1),
                        2 => max_val,
                        3 => (splitmix64(&mut self.rng) % 16).min(max_val),
                        4 => (splitmix64(&mut self.rng) % 256).min(max_val),
                        _ => (splitmix64(&mut self.rng) % 65536).min(max_val),
                    }
                } else if max_val == u64::MAX {
                    splitmix64(&mut self.rng)
                } else {
                    splitmix64(&mut self.rng) % (max_val + 1)
                };
                self.choices.push(v);
                self.cursor += 1;
                v
            }
        }
    }

    fn used_choices(&self) -> Vec<u64> {
        self.choices[..self.cursor.min(self.choices.len())].to_vec()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ShrinkStage {
    TrimTail,
    BlockDelete,
    Zero,
    Halve,
    Swap,
    LocalScan,
    Done,
}

struct ShrinkCursor {
    stage: ShrinkStage,
    pass: usize,
    evals: usize,
    changed_in_pass: bool,
    idx: usize,
    block_idx: usize,
    halve_step: u32,
    scan_step: u64,
    last_cand: Vec<u64>,
}

const BLOCK_SIZES: [usize; 4] = [8, 4, 2, 1];

impl ShrinkCursor {
    fn new() -> Self {
        Self {
            stage: ShrinkStage::TrimTail,
            pass: 0,
            evals: 0,
            changed_in_pass: false,
            idx: 0,
            block_idx: 0,
            halve_step: 1,
            scan_step: 1,
            last_cand: Vec::new(),
        }
    }

    fn is_shortlex_smaller(cand: &[u64], best: &[u64]) -> bool {
        if cand.len() != best.len() {
            return cand.len() < best.len();
        }
        cand < best
    }

    fn next_candidate(&mut self, best: &[u64]) -> Option<Vec<u64>> {
        if self.evals >= MAX_SHRINK_EVALS || self.stage == ShrinkStage::Done {
            return None;
        }
        loop {
            match self.stage {
                ShrinkStage::TrimTail => {
                    if best.is_empty() {
                        self.stage = ShrinkStage::BlockDelete;
                        self.block_idx = 0;
                        self.idx = 0;
                        continue;
                    }
                    let trim_to = match self.idx {
                        0 => 0,
                        1 => best.len() / 2,
                        2 => best.len().saturating_sub(1),
                        _ => {
                            self.stage = ShrinkStage::BlockDelete;
                            self.block_idx = 0;
                            self.idx = 0;
                            continue;
                        }
                    };
                    self.idx += 1;
                    if trim_to < best.len() {
                        let cand = best[..trim_to].to_vec();
                        self.evals += 1;
                        self.last_cand = cand.clone();
                        return Some(cand);
                    }
                }
                ShrinkStage::BlockDelete => {
                    if self.block_idx >= BLOCK_SIZES.len() {
                        self.stage = ShrinkStage::Zero;
                        self.idx = 0;
                        continue;
                    }
                    let bsz = BLOCK_SIZES[self.block_idx];
                    if bsz >= best.len() || self.idx >= best.len() {
                        self.block_idx += 1;
                        self.idx = 0;
                        continue;
                    }
                    let end = (self.idx + bsz).min(best.len());
                    let mut cand = Vec::with_capacity(best.len() - (end - self.idx));
                    cand.extend_from_slice(&best[..self.idx]);
                    cand.extend_from_slice(&best[end..]);
                    self.idx += bsz;
                    self.evals += 1;
                    self.last_cand = cand.clone();
                    return Some(cand);
                }
                ShrinkStage::Zero => {
                    while self.idx < best.len() && best[self.idx] == 0 {
                        self.idx += 1;
                    }
                    if self.idx >= best.len() {
                        self.stage = ShrinkStage::Halve;
                        self.idx = 0;
                        self.halve_step = 1;
                        continue;
                    }
                    let mut cand = best.to_vec();
                    cand[self.idx] = 0;
                    self.idx += 1;
                    self.evals += 1;
                    self.last_cand = cand.clone();
                    return Some(cand);
                }
                ShrinkStage::Halve => {
                    if self.idx >= best.len() {
                        self.stage = ShrinkStage::Swap;
                        self.idx = 0;
                        continue;
                    }
                    let cur = best[self.idx];
                    let next_val = cur >> self.halve_step;
                    if cur <= 1 || next_val == 0 || next_val >= cur {
                        self.idx += 1;
                        self.halve_step = 1;
                        continue;
                    }
                    let mut cand = best.to_vec();
                    cand[self.idx] = next_val;
                    self.halve_step += 1;
                    self.evals += 1;
                    self.last_cand = cand.clone();
                    return Some(cand);
                }
                ShrinkStage::Swap => {
                    while self.idx + 1 < best.len() && best[self.idx] <= best[self.idx + 1] {
                        self.idx += 1;
                    }
                    if self.idx + 1 >= best.len() {
                        self.stage = ShrinkStage::LocalScan;
                        self.idx = 0;
                        self.scan_step = 1;
                        continue;
                    }
                    let mut cand = best.to_vec();
                    cand.swap(self.idx, self.idx + 1);
                    self.idx += 1;
                    self.evals += 1;
                    self.last_cand = cand.clone();
                    return Some(cand);
                }
                ShrinkStage::LocalScan => {
                    if self.idx >= best.len() {
                        self.pass += 1;
                        if self.changed_in_pass && self.pass < MAX_SHRINK_PASSES {
                            self.changed_in_pass = false;
                            self.stage = ShrinkStage::TrimTail;
                            self.idx = 0;
                            self.block_idx = 0;
                            self.halve_step = 1;
                            self.scan_step = 1;
                            continue;
                        }
                        self.stage = ShrinkStage::Done;
                        return None;
                    }
                    let cur = best[self.idx];
                    if cur == 0 || self.scan_step > 64 || self.scan_step > cur {
                        self.idx += 1;
                        self.scan_step = 1;
                        continue;
                    }
                    let mut cand = best.to_vec();
                    cand[self.idx] = cur - self.scan_step;
                    self.scan_step += 1;
                    self.evals += 1;
                    self.last_cand = cand.clone();
                    return Some(cand);
                }
                ShrinkStage::Done => return None,
            }
        }
    }

    fn note_accepted(&mut self) {
        self.changed_in_pass = true;
        if self.stage == ShrinkStage::TrimTail || self.stage == ShrinkStage::BlockDelete {
            self.idx = 0;
        } else if self.stage == ShrinkStage::LocalScan {
            self.scan_step = 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RunnerPhase {
    InitErr,
    Generate,
    Replay,
    Shrink,
    Finished,
}

pub struct BmPropRunner {
    cfg: PropConfig,
    phase: RunnerPhase,
    iter: u64,
    valid_runs: u64,
    max_iters: u64,
    deadline: Option<Instant>,
    cur_seed: u64,
    fail_seed: u64,
    tape: BmTape,
    best_choices: Vec<u64>,
    best_msg: String,
    best_notes: Vec<String>,
    shrinker: ShrinkCursor,
    shrinks_accepted: usize,
    failed: bool,
    err_cstr: CString,
}

impl BmPropRunner {
    fn new(cfg: PropConfig) -> Self {
        if let Some(e) = cfg.config_err.as_deref() {
            let err_cstr = make_cstr(e);
            return Self {
                cfg,
                phase: RunnerPhase::InitErr,
                iter: 0,
                valid_runs: 0,
                max_iters: 0,
                deadline: None,
                cur_seed: 0,
                fail_seed: 0,
                tape: BmTape::new_replay(Vec::new()),
                best_choices: Vec::new(),
                best_msg: String::new(),
                best_notes: Vec::new(),
                shrinker: ShrinkCursor::new(),
                shrinks_accepted: 0,
                failed: true,
                err_cstr,
            };
        }
        if let Some(ref tok) = cfg.replay_token {
            let choices = decode_bt1(tok).unwrap_or_default();
            return Self {
                cfg,
                phase: RunnerPhase::Replay,
                iter: 0,
                valid_runs: 0,
                max_iters: 1,
                deadline: None,
                cur_seed: 0,
                fail_seed: 0,
                tape: BmTape::new_replay(choices),
                best_choices: Vec::new(),
                best_msg: String::new(),
                best_notes: Vec::new(),
                shrinker: ShrinkCursor::new(),
                shrinks_accepted: 0,
                failed: false,
                err_cstr: make_cstr(""),
            };
        }
        let max_iters = if let Some(n) = cfg.fuzz_iters {
            n
        } else if cfg.explicit_seeds {
            cfg.seed_count
        } else if cfg.fuzz_dur.is_some() {
            u64::MAX
        } else {
            DEFAULT_PROP_ITERS
        };
        let deadline = cfg.fuzz_dur.map(|d| Instant::now() + d);
        Self {
            cfg,
            phase: RunnerPhase::Generate,
            iter: 0,
            valid_runs: 0,
            max_iters,
            deadline,
            cur_seed: 0,
            fail_seed: 0,
            tape: BmTape::new_generate(0),
            best_choices: Vec::new(),
            best_msg: String::new(),
            best_notes: Vec::new(),
            shrinker: ShrinkCursor::new(),
            shrinks_accepted: 0,
            failed: false,
            err_cstr: make_cstr(""),
        }
    }

    fn format_failure(&self, msg: &str, notes: &[String], choices: &[u64], is_replay: bool) -> String {
        let tok = encode_bt1(choices);
        let note_str = if notes.is_empty() {
            String::new()
        } else {
            format!(" [{}]", notes.join(", "))
        };
        if is_replay {
            format!("{msg}{note_str} (replay={tok})")
        } else {
            format!("{msg}{note_str} (seed={}, shrinks={}, replay={tok})", self.fail_seed, self.shrinks_accepted)
        }
    }

    fn next_run(&mut self) -> bool {
        match self.phase {
            RunnerPhase::InitErr | RunnerPhase::Finished => false,
            RunnerPhase::Replay => {
                if self.iter > 0 {
                    self.phase = RunnerPhase::Finished;
                    return false;
                }
                self.iter = 1;
                true
            }
            RunnerPhase::Generate => {
                let done_dur = self.deadline.is_some_and(|dl| self.iter > 0 && Instant::now() >= dl);
                if self.iter >= self.max_iters || done_dur {
                    if self.max_iters > 0 && self.valid_runs == 0 {
                        self.failed = true;
                        self.err_cstr = make_cstr("unsatisfiable t.assume(...): 0 valid runs passed assumption filter");
                    }
                    self.phase = RunnerPhase::Finished;
                    return false;
                }
                let seed = self.cfg.seed_start.wrapping_add(self.iter);
                self.cur_seed = seed;
                self.iter += 1;
                self.tape = BmTape::new_generate(seed);
                true
            }
            RunnerPhase::Shrink => {
                if let Some(cand) = self.shrinker.next_candidate(&self.best_choices) {
                    self.tape = BmTape::new_replay(cand);
                    true
                } else {
                    self.failed = true;
                    let msg = self.format_failure(&self.best_msg, &self.best_notes, &self.best_choices, false);
                    self.err_cstr = make_cstr(&msg);
                    self.phase = RunnerPhase::Finished;
                    false
                }
            }
        }
    }

    fn report_run(&mut self, failed: bool, rejected: bool, fail_msg: &str) {
        let was_rejected = rejected || self.tape.rejected;
        match self.phase {
            RunnerPhase::Replay => {
                if failed && !was_rejected {
                    self.failed = true;
                    let used = self.tape.used_choices();
                    let msg = self.format_failure(fail_msg, &self.tape.notes, &used, true);
                    self.err_cstr = make_cstr(&msg);
                } else if was_rejected || self.tape.overrun {
                    self.failed = true;
                    self.err_cstr = make_cstr("replay token failed closed: assumption rejected or tape overrun");
                }
                self.phase = RunnerPhase::Finished;
            }
            RunnerPhase::Generate => {
                if failed && !was_rejected {
                    self.valid_runs += 1;
                    self.fail_seed = self.cur_seed;
                    self.best_choices = self.tape.used_choices();
                    self.best_msg = fail_msg.to_string();
                    self.best_notes = self.tape.notes.clone();
                    self.shrinker = ShrinkCursor::new();
                    self.phase = RunnerPhase::Shrink;
                } else if !was_rejected {
                    self.valid_runs += 1;
                }
            }
            RunnerPhase::Shrink => {
                if failed && !was_rejected && !self.tape.overrun {
                    let used = self.tape.used_choices();
                    if ShrinkCursor::is_shortlex_smaller(&used, &self.best_choices) {
                        self.best_choices = used;
                        self.best_msg = fail_msg.to_string();
                        self.best_notes = self.tape.notes.clone();
                        self.shrinks_accepted += 1;
                        self.shrinker.note_accepted();
                    }
                }
            }
            RunnerPhase::InitErr | RunnerPhase::Finished => {}
        }
    }
}

fn make_cstr(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new(s.replace('\0', "")).unwrap())
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_config_args(argc: c_int, argv: *mut *mut c_char) {
    let mut args = Vec::new();
    if argc > 0 && !argv.is_null() {
        for i in 0..(argc as usize) {
            let p = *argv.add(i);
            if !p.is_null() {
                args.push(CStr::from_ptr(p).to_string_lossy().into_owned());
            } else {
                args.push(String::new());
            }
        }
    }
    let parsed = parse_args_slice(&args);
    let lock = PROP_CONFIG.get_or_init(|| RwLock::new(PropConfig::default()));
    let mut w = lock.write().unwrap_or_else(|e| e.into_inner());
    *w = parsed;
}

#[no_mangle]
pub extern "C" fn bm_prop_runner_new() -> *mut BmPropRunner {
    Box::into_raw(Box::new(BmPropRunner::new(active_config())))
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_next(r: *mut BmPropRunner) -> bool {
    if r.is_null() {
        return false;
    }
    (*r).next_run()
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_tape(r: *mut BmPropRunner) -> *mut BmTape {
    if r.is_null() {
        return ptr::null_mut();
    }
    &mut (*r).tape as *mut BmTape
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_report(
    r: *mut BmPropRunner,
    failed: bool,
    rejected: bool,
    fail_msg: *const c_char,
) {
    if r.is_null() {
        return;
    }
    let msg = if fail_msg.is_null() {
        "property failed".to_string()
    } else {
        CStr::from_ptr(fail_msg).to_string_lossy().into_owned()
    };
    (*r).report_run(failed, rejected, &msg);
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_failed(r: *const BmPropRunner) -> bool {
    !r.is_null() && (*r).failed
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_err(r: *const BmPropRunner) -> *const c_char {
    if r.is_null() {
        return c"".as_ptr();
    }
    (*r).err_cstr.as_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn bm_prop_runner_free(r: *mut BmPropRunner) {
    if !r.is_null() {
        drop(Box::from_raw(r));
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_bool(t: *mut BmTape) -> bool {
    if t.is_null() {
        return false;
    }
    (*t).draw_raw(1, false, None) != 0
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_byte(t: *mut BmTape) -> u8 {
    if t.is_null() {
        return 0;
    }
    (*t).draw_raw(255, true, None) as u8
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_int(t: *mut BmTape, lo: i64, hi: i64) -> i64 {
    if t.is_null() || lo >= hi {
        return lo;
    }
    let tape = &mut *t;
    if lo >= 0 {
        let span = lo.abs_diff(hi);
        let u = tape.draw_raw(span, true, None);
        return lo.wrapping_add(u as i64);
    }
    if hi <= 0 {
        let span = lo.abs_diff(hi);
        let u = tape.draw_raw(span, true, None);
        return hi.wrapping_sub(u as i64);
    }
    let sign = tape.draw_raw(1, true, None);
    if sign == 0 {
        let mag = tape.draw_raw(hi as u64, true, None);
        mag as i64
    } else {
        let neg_max = (-(lo.wrapping_add(1))) as u64;
        let mag = tape.draw_raw(neg_max, true, None);
        (-1i64).wrapping_sub(mag as i64)
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_coin(t: *mut BmTape, max_len: i64, cur_len: i64) -> bool {
    if t.is_null() || max_len <= 0 || cur_len >= max_len {
        return false;
    }
    (*t).draw_raw(1, false, Some(75)) != 0
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_str(t: *mut BmTape, max_len: i64) -> BmStr {
    if t.is_null() || max_len <= 0 {
        return BmStr::empty();
    }
    let cap = max_len.clamp(0, 256) as usize;
    let mut buf = Vec::with_capacity(cap.min(32));
    while buf.len() < cap && bm_tape_coin(t, cap as i64, buf.len() as i64) {
        let idx = (*t).draw_raw((PRINTABLE_ASCII.len() - 1) as u64, true, None) as usize;
        buf.push(PRINTABLE_ASCII[idx]);
    }
    BmStr::from_rust_bytes(&buf)
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_bytes(t: *mut BmTape, max_len: i64) -> BmBytes {
    if t.is_null() || max_len <= 0 {
        return BmBytes::empty();
    }
    let cap = max_len.clamp(0, 256) as usize;
    let mut buf = Vec::with_capacity(cap.min(32));
    while buf.len() < cap && bm_tape_coin(t, cap as i64, buf.len() as i64) {
        buf.push(bm_tape_byte(t));
    }
    bm_bytes_from_raw(buf.as_ptr(), buf.len() as u64)
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_uuid(t: *mut BmTape) -> BmUuid {
    let mut bytes = [0u8; 16];
    if !t.is_null() {
        for b in &mut bytes {
            *b = bm_tape_byte(t);
        }
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    BmUuid { bytes }
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_mark_rejected(t: *mut BmTape) {
    if !t.is_null() {
        (*t).rejected = true;
    }
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_was_rejected(t: *const BmTape) -> bool {
    !t.is_null() && (*t).rejected
}

#[no_mangle]
pub unsafe extern "C" fn bm_tape_show(t: *mut BmTape, label: BmStr, val: BmStr) {
    if t.is_null() {
        return;
    }
    let lbl = String::from_utf8_lossy(label.as_bytes());
    let vs = String::from_utf8_lossy(val.as_bytes());
    let tape = &mut *t;
    if tape.notes.len() < 16 {
        tape.notes.push(format!("{lbl}={vs}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_cfg<F: FnOnce()>(cfg: PropConfig, f: F) {
        TEST_CFG_OVERRIDE.with(|c| *c.borrow_mut() = Some(cfg));
        f();
        TEST_CFG_OVERRIDE.with(|c| *c.borrow_mut() = None);
    }

    #[test]
    fn zero_is_simplest_and_full_i64_range_never_overflows() {
        let mut t = BmTape::new_replay(vec![0; 16]);
        unsafe {
            assert!(!bm_tape_bool(&mut t));
            assert_eq!(bm_tape_byte(&mut t), 0);
            assert_eq!(bm_tape_int(&mut t, 5, 100), 5);
            assert_eq!(bm_tape_int(&mut t, -100, -5), -5);
            assert_eq!(bm_tape_int(&mut t, i64::MIN, i64::MAX), 0);
            assert_eq!(bm_tape_int(&mut t, -50, 50), 0);
            let mut t_neg = BmTape::new_replay(vec![1, 0]);
            assert_eq!(bm_tape_int(&mut t_neg, i64::MIN, i64::MAX), -1);
            let mut t_min = BmTape::new_replay(vec![1, (-(i64::MIN + 1)) as u64]);
            assert_eq!(bm_tape_int(&mut t_min, i64::MIN, i64::MAX), i64::MIN);
            let mut t_max = BmTape::new_replay(vec![0, i64::MAX as u64]);
            assert_eq!(bm_tape_int(&mut t_max, i64::MIN, i64::MAX), i64::MAX);
            let mut t_str = BmTape::new_replay(vec![1, 0, 0]);
            assert_eq!(bm_tape_str(&mut t_str, 4).as_bytes(), b"a");
            let mut t_uuid = BmTape::new_replay(vec![0; 16]);
            let u = bm_tape_uuid(&mut t_uuid);
            assert_eq!(u.bytes[6] >> 4, 4);
            assert_eq!(u.bytes[8] >> 6, 2);
        }
    }

    #[test]
    fn bt1_round_trips_and_rejects_corruption() {
        let sample = vec![0, 1, 42, 128, u64::MAX, 7];
        let tok = encode_bt1(&sample);
        assert!(tok.starts_with("bt1_"));
        assert_eq!(decode_bt1(&tok).unwrap(), sample);
        assert!(decode_bt1("bad_0102").is_err());
        let mut flipped = tok.clone().into_bytes();
        let last = flipped.len() - 1;
        flipped[last] = if flipped[last] == b'0' { b'1' } else { b'0' };
        assert!(decode_bt1(&String::from_utf8(flipped).unwrap()).is_err());
        assert!(decode_bt1(&tok[..tok.len() - 2]).is_err());
    }

    #[test]
    fn shrinker_minimizes_int_threshold_and_list_sum() {
        let cfg = PropConfig { seed_start: 7, fuzz_iters: Some(200), ..PropConfig::default() };
        let mut err = String::new();
        with_cfg(cfg, || unsafe {
            let r = bm_prop_runner_new();
            while bm_prop_runner_next(r) {
                let t = bm_prop_runner_tape(r);
                let x = bm_tape_int(t, 0, 1000);
                bm_tape_show(t, BmStr::from_rust_str("x"), BmStr::from_rust_str(&x.to_string()));
                let fail = x >= 42;
                bm_prop_runner_report(r, fail, false, c"x >= 42".as_ptr());
            }
            assert!(bm_prop_runner_failed(r));
            err = CStr::from_ptr(bm_prop_runner_err(r)).to_string_lossy().into_owned();
            bm_prop_runner_free(r);
        });
        assert!(err.contains("[x=42]"), "expected shrunk x=42, got {err}");
        assert!(err.contains("replay=bt1_"), "missing replay token: {err}");
        let tok = err.split("replay=").nth(1).unwrap().trim_end_matches(')');
        assert_eq!(decode_bt1(tok).unwrap(), vec![42]);

        let mut list_err = String::new();
        with_cfg(PropConfig { seed_start: 3, fuzz_iters: Some(200), ..PropConfig::default() }, || unsafe {
            let r = bm_prop_runner_new();
            while bm_prop_runner_next(r) {
                let t = bm_prop_runner_tape(r);
                let mut sum = 0i64;
                let mut len = 0i64;
                while len < 12 && bm_tape_coin(t, 12, len) {
                    sum += bm_tape_int(t, 0, 100);
                    len += 1;
                }
                bm_tape_show(t, BmStr::from_rust_str("sum"), BmStr::from_rust_str(&sum.to_string()));
                bm_prop_runner_report(r, sum >= 100, false, c"sum >= 100".as_ptr());
            }
            assert!(bm_prop_runner_failed(r));
            list_err = CStr::from_ptr(bm_prop_runner_err(r)).to_string_lossy().into_owned();
            bm_prop_runner_free(r);
        });
        assert!(list_err.contains("[sum=100]"), "expected minimal sum=100, got {list_err}");
    }

    #[test]
    fn replay_fails_closed_on_rejection_and_overrun() {
        let tok = encode_bt1(&[0]);
        with_cfg(PropConfig { replay_token: Some(tok.clone()), ..PropConfig::default() }, || unsafe {
            let r = bm_prop_runner_new();
            assert!(bm_prop_runner_next(r));
            let t = bm_prop_runner_tape(r);
            bm_tape_mark_rejected(t);
            bm_prop_runner_report(r, false, true, c"".as_ptr());
            assert!(bm_prop_runner_failed(r));
            bm_prop_runner_free(r);
        });
        with_cfg(PropConfig { replay_token: Some(tok), ..PropConfig::default() }, || unsafe {
            let r = bm_prop_runner_new();
            assert!(bm_prop_runner_next(r));
            let t = bm_prop_runner_tape(r);
            let _ = bm_tape_bool(t);
            let _ = bm_tape_bool(t);
            bm_prop_runner_report(r, false, false, c"".as_ptr());
            assert!(bm_prop_runner_failed(r));
            bm_prop_runner_free(r);
        });
    }

    #[test]
    fn unsatisfiable_assume_fails_closed() {
        with_cfg(PropConfig { fuzz_iters: Some(10), ..PropConfig::default() }, || unsafe {
            let r = bm_prop_runner_new();
            while bm_prop_runner_next(r) {
                let t = bm_prop_runner_tape(r);
                bm_tape_mark_rejected(t);
                bm_prop_runner_report(r, false, true, c"".as_ptr());
            }
            assert!(bm_prop_runner_failed(r));
            let err = CStr::from_ptr(bm_prop_runner_err(r)).to_string_lossy().into_owned();
            assert!(err.contains("unsatisfiable"), "unexpected err: {err}");
            bm_prop_runner_free(r);
        });
    }
}

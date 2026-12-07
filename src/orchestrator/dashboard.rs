use std::time::Duration;

use crate::{
    fuzzer::app_info::MetaData,
    orchestrator::run_statistics::{FailureKind, SolverStats},
};

use comfy_table::{Cell, CellAlignment, Color, Table};
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};

use crate::fuzzer::helpers::get_hms_parts;

pub struct Dashboard {
    _mp: MultiProgress,
    _seperators: Vec<ProgressBar>,
    status_pb: ProgressBar,
    iterations_pb: ProgressBar,
    sat_unsat_pb: ProgressBar,
    solver_table_pb: ProgressBar,
}

pub struct IterationInfo {
    pub total: u32,
    pub amount_random: u32,
    pub amount_planted: u32,
    pub amount_sat: u32,
    pub amount_unsat: u32,
    pub average_conflicts: f32,
}

pub enum WorkerState {
    Running { worker_count: u8 },
    Interrupted { worker_count: u8 },
    Done,
}

impl WorkerState {
    pub fn new(worker_count: u8, is_interrupted: bool) -> Self {
        if worker_count == 0 {
            Self::Done
        } else if is_interrupted {
            Self::Interrupted { worker_count }
        } else {
            Self::Running { worker_count }
        }
    }

    fn get_message(&self) -> String {
        match self {
            WorkerState::Interrupted { worker_count } => format!(
                "User interrupted! Terminating gracefully... ({worker_count} Workers still active)"
            ),
            WorkerState::Running { worker_count } => {
                format!("Fuzzing ({worker_count} workers)")
            }
            WorkerState::Done => "Workers done, processing results!".to_string(),
        }
    }
}

impl Dashboard {
    pub fn new(mp: MultiProgress, meta_data: MetaData, master_seed: u64) -> Self {
        let create_pb = |templ: &str| {
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(ProgressStyle::with_template(templ).expect("invalid template provided"));
            pb
        };
        let mut seps = vec![];
        let program_info_pb = create_pb("{msg:.red}");
        program_info_pb
            .finish_with_message(format!("PBFuzz - {} | Seed: {master_seed}", meta_data));
        seps.push(program_info_pb);
        let status_pb = create_pb("{msg:.green}");
        let iterations_pb = create_pb("{msg}");
        let sat_unsat_pb = create_pb("{msg}");
        seps.push(create_empty_line(&mp));
        let solver_table_pb = create_pb("{msg}");
        Self {
            _mp: mp,
            _seperators: seps,
            iterations_pb,
            sat_unsat_pb,
            status_pb,
            solver_table_pb,
        }
    }

    pub fn update<'a>(
        &self,
        elapsed: &Duration,
        iterations: &IterationInfo,
        state: &WorkerState,
        solver_stats: impl Iterator<Item = (&'a String, &'a SolverStats)>,
    ) {
        let Dashboard {
            _mp,
            _seperators,
            status_pb,
            iterations_pb,
            sat_unsat_pb,
            solver_table_pb,
        } = self;
        let (h, m, s) = get_hms_parts(elapsed);
        status_pb.set_message(format!("[{h:02}:{m:02}:{s:02}] {}", state.get_message()));
        let total = iterations.total;
        let throughput = total as f64 / elapsed.as_secs_f64().max(0.001);
        let pct = |n: u32| {
            if total > 0 {
                n as f64 * 100.0 / total as f64
            } else {
                0.0
            }
        };
        iterations_pb.set_message(format!(
            "Iterations {total}  ({throughput:.2}/s)   random {:.0}%  planted {:.0}%",
            pct(iterations.amount_random),
            pct(iterations.amount_planted)
        ));

        let sat = iterations.amount_sat;
        let unsat = iterations.amount_unsat;
        let total = sat + unsat;
        let sat_percentage = if total == 0 {
            0.0
        } else {
            (sat as f32 / total as f32) * 100.0
        };
        sat_unsat_pb.set_message(format!(
            "SAT: {}   UNSAT: {}   ({:.2}% SAT)   Average conflicts: {:.2}",
            sat, unsat, sat_percentage, iterations.average_conflicts
        ));
        let solver_table = create_failure_table(solver_stats);
        solver_table_pb.set_message(solver_table.to_string());
    }

    pub fn finish(&self, elapsed: &Duration) {
        let Dashboard {
            _mp,
            _seperators,
            iterations_pb,
            sat_unsat_pb,
            status_pb,
            solver_table_pb,
        } = self;
        solver_table_pb.finish();
        let (h, m, s) = get_hms_parts(elapsed);
        status_pb.finish_with_message(format!("{h:02}:{m:02}:{s:02} | Done!"));
        iterations_pb.finish();
        sat_unsat_pb.finish();
    }
}

const COL_COUNT: usize = 10;
pub fn create_failure_table<'a>(
    stats_per_solver: impl Iterator<Item = (&'a String, &'a SolverStats)>,
) -> Table {
    let mut table = Table::new();
    let failure_kinds = FailureKind::ALL;
    let mut header = Vec::with_capacity(COL_COUNT);
    header.push("solver");
    header.push("timeouts");
    for fk in &failure_kinds {
        header.push(fk.short_str());
    }
    table.set_header(header);
    for (solver, stats) in stats_per_solver {
        let mut row = Vec::with_capacity(COL_COUNT);
        row.push(Cell::new(solver));
        let mut cell = Cell::new(stats.timeouts).set_alignment(CellAlignment::Right);
        if stats.timeouts > 0 {
            cell = cell.fg(Color::DarkYellow);
        };
        row.push(cell);
        let failures = &stats.failures;
        for kind in &failure_kinds {
            let count = failures.count(kind);
            let mut cell = Cell::new(count).set_alignment(CellAlignment::Right);
            if count > 0 {
                cell = cell.fg(Color::Red);
            }
            row.push(cell);
        }
        table.add_row(row);
    }
    table
}

fn create_empty_line(mp: &MultiProgress) -> ProgressBar {
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(ProgressStyle::with_template("{msg}").expect("invalid template provided"));
    pb.finish_with_message(" ");
    pb
}

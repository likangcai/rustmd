pub mod engine_manager;

use std::collections::HashMap;
use tauri::{AppHandle, Emitter, Manager};

use crate::state::{AppState, ConvertJob, ConvertStatus};

pub fn is_plugin_available(app: &AppHandle) -> bool {
    crate::plugins::runtime::is_installed(app, "convert_md")
}

pub fn enqueue(
    app: &AppHandle,
    state: &AppState,
    inputs: Vec<String>,
    output_dir: Option<String>,
) -> Result<Vec<ConvertJob>, String> {
    if !is_plugin_available(app) {
        return Err("PLUGIN_REQUIRED:convert_md:文件转 MD 需要安装 convert_md 插件".into());
    }
    let dir = match output_dir {
        Some(d) => crate::io::path::normalize_path(&d)?.to_string_lossy().to_string(),
        None => {
            let first = crate::io::path::normalize_path(inputs.first().ok_or("没有待转换文件")?)?;
            first
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| std::env::temp_dir().to_string_lossy().to_string())
        }
    };
    let mut jobs = Vec::new();
    {
        let mut map = state.convert_jobs.lock().unwrap();
        for input in inputs {
            let job = ConvertJob {
                id: uuid::Uuid::new_v4().to_string(),
                input,
                output_dir: dir.clone(),
                output: None,
                status: ConvertStatus::Pending,
                error: None,
            };
            map.insert(job.id.clone(), job.clone());
            jobs.push(job);
        }
    }
    let _ = app.emit("convert-progress", serde_json::json!({ "jobs": jobs }));
    let app_clone = app.clone();
    let jobs_clone = jobs.clone();
    std::thread::spawn(move || {
        process_queue(app_clone, jobs_clone, dir);
    });
    Ok(jobs)
}

fn process_queue(app: AppHandle, jobs: Vec<ConvertJob>, output_dir: String) {
    let state = app.state::<AppState>();
    for mut job in jobs {
        {
            let mut map = state.convert_jobs.lock().unwrap();
            match map.get_mut(&job.id) {
                Some(j) if j.status == ConvertStatus::Pending => {
                    j.status = ConvertStatus::Running;
                    job.status = ConvertStatus::Running;
                }
                // 已被取消或由另一个队列线程接管，跳过
                _ => continue,
            }
        }
        emit_one(&app, &state, &job);
        match engine_manager::convert_one(&app, &job.input, &output_dir) {
            Ok(output) => {
                let mut map = state.convert_jobs.lock().unwrap();
                if let Some(j) = map.get_mut(&job.id) {
                    j.status = ConvertStatus::Success;
                    j.output = Some(output.clone());
                    job.status = ConvertStatus::Success;
                    job.output = Some(output);
                }
            }
            Err(e) => {
                let mut map = state.convert_jobs.lock().unwrap();
                if let Some(j) = map.get_mut(&job.id) {
                    j.status = ConvertStatus::Failed;
                    j.error = Some(e.clone());
                    job.status = ConvertStatus::Failed;
                    job.error = Some(e);
                }
            }
        }
        emit_one(&app, &state, &job);
    }
}

fn emit_one(app: &AppHandle, state: &AppState, job: &ConvertJob) {
    let _ = app.emit(
        "convert-progress",
        serde_json::json!({ "job": job, "jobs": all_jobs(state) }),
    );
}

pub fn all_jobs(state: &AppState) -> Vec<ConvertJob> {
    let map = state.convert_jobs.lock().unwrap();
    map.values().cloned().collect()
}

pub fn cancel(app: &AppHandle, state: &AppState, id: &str) -> bool {
    let mut map = state.convert_jobs.lock().unwrap();
    if let Some(job) = map.get_mut(id) {
        if job.status == ConvertStatus::Pending || job.status == ConvertStatus::Failed {
            job.status = ConvertStatus::Cancelled;
            let cloned = job.clone();
            drop(map);
            emit_one(app, state, &cloned);
            return true;
        }
    }
    false
}

pub fn retry(app: &AppHandle, state: &AppState, id: &str) -> Option<ConvertJob> {
    let target = {
        let mut map = state.convert_jobs.lock().unwrap();
        map.get_mut(id).and_then(|job| {
            // Running 时重试会与已在执行的 process_queue 并发写同一输出文件
            if job.status == ConvertStatus::Running {
                return None;
            }
            job.status = ConvertStatus::Pending;
            job.error = None;
            Some(job.clone())
        })
    };
    if let Some(job) = target {
        emit_one(app, state, &job);
        let app_clone = app.clone();
        // 复用首次入队时确定的输出目录，避免重试把结果写到应用数据目录
        let dir = job.output_dir.clone();
        let job_for_thread = job.clone();
        std::thread::spawn(move || {
            process_queue(app_clone, vec![job_for_thread], dir);
        });
        return Some(job);
    }
    None
}

pub fn snapshot(state: &AppState) -> HashMap<String, ConvertJob> {
    state.convert_jobs.lock().unwrap().clone()
}

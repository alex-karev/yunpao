use super::args::{ArchiveCommand, MemoryCommand};
use anyhow::Result;
use serde::Serialize;
use serde_json::json;
use yunpao::{archive, memory};

fn print(value: impl Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&value)?);
    Ok(())
}

pub(super) fn archive(command: ArchiveCommand) -> Result<()> {
    let project = std::env::current_dir()?;
    match command {
        ArchiveCommand::Save {
            topic,
            run,
            lesson,
            tags,
        } => print(archive::save(&project, &topic, &run, &lesson, &tags)?.summary),
        ArchiveCommand::List { topic, query } => {
            print(archive::list(&project, topic.as_deref(), &query)?)
        }
        ArchiveCommand::Show { topic, run } => print(archive::show(&project, &topic, &run)?),
        ArchiveCommand::Verify { topic, run } => {
            print(json!({"verified_files": archive::verify(&project, &topic, &run)?}))
        }
        ArchiveCommand::Guide => {
            print!("{}", archive::GUIDE);
            Ok(())
        }
    }
}

pub(super) fn memory(command: MemoryCommand) -> Result<()> {
    let root = memory::home()?;
    match command {
        MemoryCommand::Add { title, text, tags } => {
            print(memory::add(&root, &title, &text, &tags)?)
        }
        MemoryCommand::Edit {
            id,
            title,
            text,
            tags,
        } => print(memory::edit(&root, &id, &title, &text, &tags)?),
        MemoryCommand::Promote { topic, run } => {
            let project = std::env::current_dir()?;
            let a = archive::show(&project, &topic, &run)?;
            print(memory::promote(&root, &project, &a.summary)?)
        }
        MemoryCommand::List { query } => print(memory::list(&root, &query)?),
        MemoryCommand::Show { id } => print(memory::show(&root, &id)?),
        MemoryCommand::Remove { id } => {
            memory::remove(&root, &id)?;
            print(json!({"removed": id}))
        }
    }
}

/*
************************************************************************************************************************
* Attributes
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Modules
************************************************************************************************************************
*/
extern crate alloc;
pub mod task;
pub mod waker;

/*
************************************************************************************************************************
* Imports
************************************************************************************************************************
*/
use task::Task;
use task::TaskId;
use waker::TaskWaker;

use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use core::task::Context;
use core::task::Poll;
use core::task::Waker;
use crossbeam_queue::ArrayQueue;
use x86_64::instructions::interrupts;

/*
************************************************************************************************************************
* Macros
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Types
************************************************************************************************************************
*/

pub struct Executor {
    tasks: alloc::collections::BTreeMap<TaskId, Task>,
    task_queue: Arc<ArrayQueue<TaskId>>,
    waker_cache: BTreeMap<TaskId, Waker>,
}
impl Executor {
    pub fn new() -> Self {
        Executor {
            tasks: BTreeMap::new(),
            task_queue: Arc::new(ArrayQueue::new(100)),
            waker_cache: BTreeMap::new(),
        }
    }

    pub fn spawn(&mut self, task: Task) {
        let task_id = task.id;
        if self.tasks.insert(task.id, task).is_some() {
            panic!("task with same ID already exists");
        }
        self.task_queue.push(task_id).expect("task queue full");
    }

    pub fn run_ready_tasks(&mut self) {
        while let Some(task_id) = self.task_queue.pop() {
            let task = match self.tasks.get_mut(&task_id) {
                Some(task) => task,
                None => continue, // Task no longer exists
            };

            let waker = self
                .waker_cache
                .entry(task_id)
                .or_insert_with(|| TaskWaker::new(task_id, self.task_queue.clone()))
                .clone();

            let mut context = Context::from_waker(&waker);
            match task.poll(&mut context) {
                Poll::Ready(()) => {
                    // Task has completed
                    self.tasks.remove(&task_id);
                    self.waker_cache.remove(&task_id);
                }
                Poll::Pending => {
                    // Task is not ready yet, will be woken up later
                }
            }
        }
    }

    pub fn sleep_if_idle(&self) {
        interrupts::disable();
        if self.task_queue.is_empty() {
            interrupts::enable_and_hlt();
        } else {
            interrupts::enable();
        }
    }

    pub fn run(&mut self) {
        loop {
            self.run_ready_tasks();
            self.sleep_if_idle();
        }
    }
}
/*
************************************************************************************************************************
* Constants
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Statics
************************************************************************************************************************
*/

/*
************************************************************************************************************************
* Functions
************************************************************************************************************************
*/
/*
-----------------------------
* Initializer
-----------------------------
*/

/*
************************************************************************************************************************
* Tests
************************************************************************************************************************
*/

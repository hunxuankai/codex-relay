use super::*;
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Default)]
pub(crate) struct TestEnvironment {
    pub values: Mutex<BTreeMap<String, UserValue>>,
}

struct TestTransaction<'a> {
    environment: &'a TestEnvironment,
    staged: BTreeMap<String, UserValue>,
}

impl UserEnvironment for TestEnvironment {
    fn user_value(&self, name: &str) -> Result<UserValue, AppError> {
        Ok(self
            .values
            .lock()
            .unwrap()
            .get(&name.to_ascii_uppercase())
            .cloned()
            .unwrap_or(UserValue::Missing))
    }
    fn system_has_value(&self, _: &str) -> Result<bool, AppError> {
        Ok(false)
    }
    fn process_has_value(&self, _: &str) -> Result<bool, AppError> {
        Ok(false)
    }
    fn begin(&self) -> Result<Box<dyn UserEnvironmentTransaction + '_>, AppError> {
        Ok(Box::new(TestTransaction {
            environment: self,
            staged: BTreeMap::new(),
        }))
    }
    fn notify_changed(&self) -> bool {
        true
    }
}

impl UserEnvironmentTransaction for TestTransaction<'_> {
    fn read(&self, name: &str) -> Result<UserValue, AppError> {
        self.staged
            .get(&name.to_ascii_uppercase())
            .cloned()
            .map(Ok)
            .unwrap_or_else(|| self.environment.user_value(name))
    }
    fn stage(&mut self, name: &str, value: &UserValue) -> Result<(), AppError> {
        self.staged.insert(name.to_ascii_uppercase(), value.clone());
        Ok(())
    }
    fn commit(self: Box<Self>) -> Result<(), AppError> {
        let mut values = self.environment.values.lock().unwrap();
        for (name, value) in self.staged {
            if value == UserValue::Missing {
                values.remove(&name);
            } else {
                values.insert(name, value);
            }
        }
        Ok(())
    }
    fn roll_back(self: Box<Self>) -> Result<(), AppError> {
        Ok(())
    }
}

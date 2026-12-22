// SPDX-FileCopyrightText: 2024 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JClass, JString},
};

use crate::background_execution::processing::{init_dismissal_environment, init_environment};

/// This method gets called from the Android Messaging Service
#[unsafe(export_name = "Java_ms_air_NativeLib_process_1new_1messages")]
pub extern "C" fn process_new_messages<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    content: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> Result<_, NativeError> {
        let input = content.try_to_string(env)?;
        let batch = init_environment(&input).ok_or(NativeError::ProcessMessage)?;
        Ok(env.new_string(serde_json::to_string(&batch)?)?)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

/// This method gets called from the notification dismissal `BroadcastReceiver` to persist the
/// chat's `notified_until` watermark.
#[unsafe(export_name = "Java_ms_air_NativeLib_notification_1dismissed")]
pub extern "C" fn notification_dismissed<'local>(
    mut env: EnvUnowned<'local>,
    _class: JClass<'local>,
    content: JString<'local>,
) -> JString<'local> {
    env.with_env(|env| -> Result<_, NativeError> {
        let input = content.try_to_string(env)?;
        init_dismissal_environment(&input).ok_or(NativeError::Dismissal)?;
        Ok(env.new_string("")?)
    })
    .resolve::<ThrowRuntimeExAndDefault>()
}

#[derive(Debug, thiserror::Error)]
enum NativeError {
    #[error(transparent)]
    Jni(#[from] jni::errors::Error),
    #[error("Failed to process new messages")]
    ProcessMessage,
    #[error("Failed to serialize notification batch: {0}")]
    Serialize(#[from] serde_json::Error),
    #[error("Failed to process notification dismissal")]
    Dismissal,
}

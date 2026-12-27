//! Common operations on the gameplay state.
//!
//! These helpers separate shared voter registration, vote handling, poll reporting, and
//! administrative state from the algorithms used by individual modes.

use std::{cmp::Reverse, collections::HashMap};

use crate::{core::{
    events::{AdminAction, Gamemode, MessageType, SilEvent},
    error::ErrorCode,
    logging::{LogEntry, Task, Severity},
}, emulation::button::Button, gameplay::gamemodes::Vote, networking::protocol};

use super::Gamestate;

impl Gamestate {
    /// Registers a client with an empty vote and unit power; an existing registration is
    /// preserved.
    pub(super) fn registerVoter(&mut self, uid: u16) {
        // Register voter
        self.voteMap.entry(uid).or_insert(Vote::new_user());
    }

    /// Removes the client and its retained vote and power. Logs a warning if the client is
    /// unknown.
    pub(super) fn removeVoter(&mut self, uid: u16) {
        // Remove voter
        if let None = self.voteMap.remove(&uid) {
            LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::UnknownVoter,
                format!("Attempted to remove unknown voter {uid}"), None).emit(&self.logTx);
        }
    }

    /// Replaces the latest vote of a registered client. Invalid buttons and unknown clients are
    /// rejected and logged; voting power is preserved.
    pub(super) fn castVote(&mut self, uid: u16, input: Button) {
        if input == Button::Invalid {
            LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::InputInvalid,
                format!("Invalid button from voter {uid}"), None).emit(&self.logTx);
            return;
        }
        // Update voter
        if let Some(vote) = self.voteMap.get_mut(&uid) {
            vote.input = input as i32;
        } else {
            LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::UnknownVoter,
                format!("Vote from unknown voter {uid}"), None).emit(&self.logTx);
        }
    }

    /// Resets all inputs to the no-vote sentinel while preserving the voter registry and power.
    pub(super) fn clearVotes(&mut self) {
        // Clear votes
        for vote in self.voteMap.values_mut() {
            vote.input = -1;
        }
    }
    /// Counts registered clients' nonempty votes by button ID, without weighting by voting power
    /// or modifying the registry.
    pub(super) fn countVotes(&self) -> HashMap<i32, i32> {
        let mut voteCount: HashMap<i32, i32> = HashMap::new();

        for vote in self.voteMap.values() {
            if vote.input != -1 {
                *voteCount.entry(vote.input).or_insert(0) += 1;
            }
        }

        voteCount
    }
    /// Counts nonempty votes and resets every input in the same traversal, preserving
    /// registration and power.
    pub(super) fn clearCountVotes(&mut self) -> HashMap<i32, i32> {
        let mut voteCount: HashMap<i32, i32> = HashMap::new();

        for vote in self.voteMap.values_mut() {
            if vote.input != -1 {
                *voteCount.entry(vote.input).or_insert(0) += 1;
            }
            vote.input = -1;
        }

        voteCount
    }
    /// Publishes the current raw vote totals, placing the selected input first and sorting other
    /// inputs by descending count. The list is truncated to `poll_actions`; a missing winner is
    /// logged instead.
    ///
    /// Call before clearing votes. This helper does not check the mode's `polling` option.
    pub(super) fn publishPoll(&mut self, winningId: i32) {
        let voteCount = self.countVotes();
        let Some(&winningCount) = voteCount.get(&winningId) else {
            LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::NoAction.forGamemode(self.state),
                format!("Selected input {winningId} not present in vote count"), None).emit(&self.logTx);
            return;
        };
        // Place selected input first, then sort remaining inputs by popularity
        let mut v: Vec<(i32, i32)> = voteCount.into_iter().collect();
        v.sort_by_key(|&(input, count)| (input != winningId, Reverse(count)));

        let pollcount = self.settings.poll_actions;

        v.truncate(pollcount);

        let description = format!("Voted {} at {} times", winningId, winningCount);
        LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::VoteCast.forGamemode(self.state),
            description.clone(), None).emit(&self.logTx);
        let _ = self.bcTx.send(SilEvent::ServerMessage(MessageType::Info(description)));

        // Send polling statistics
        match protocol::createPollingJson(v) {
            Ok(json) => {
                let _ = self.bcTx.send(
                    SilEvent::PollUpdate(json.to_string())
                );
            },
            Err(e) => LogEntry::new(Task::Gameplay, Severity::Error, ErrorCode::PollSerializeFailed,
                "Failed to serialize poll", Some(e.to_string())).emit(&self.logTx),
        }
    }
    /// Converts the selected numeric ID to a button and publishes a `SelectedInput` event for the
    /// emulator service. Logs failed broadcasts.
    pub(super) fn submitInput(&mut self, winningId: i32) {
        if let Err(e) = self.bcTx.send(SilEvent::SelectedInput(Button::from(winningId as u8))) {
            LogEntry::new(Task::Gameplay, Severity::Error, ErrorCode::ServiceFailed,
                "Failed to publish selected input", Some(e.to_string())).emit(&self.logTx);
        }
    }
    /// Returns `true` when no clients are registered or no registered client has voted,
    /// publishing an informational message for the idle cycle.
    pub(super) fn if_idle(&mut self) -> bool {
        if self.voteMap.is_empty() {
            self.bcTx.send(SilEvent::ServerMessage(MessageType::Info(
                format!("There are no detected users connected for this cycle")
                .to_string())));
            return true;
        } else if self.voteMap.values().any(|vote| vote.input != -1) {
            return false;
        }
        self.bcTx.send(SilEvent::ServerMessage(MessageType::Info(
            format!("There are no detected input votes for this cycle")
                .to_string())));
        true
    }
    /// Publishes an authoritative snapshot of the mode, session settings, voter IDs and powers,
    /// and active interval. Voters are sorted by ID; Paused reports a null period.
    pub(super) fn publishAdminState(&self) {
        let mut voters: Vec<_> = self.voteMap.iter().collect();
        voters.sort_by_key(|(id, _)| **id);
        let voters: Vec<_> = voters.into_iter().map(|(id, vote)| {
            serde_json::json!({ "id": *id, "power": vote.power })
        }).collect();
        let period = if self.state == Gamemode::Paused {
            None
        } else {
            Some(self.interval.period().as_millis() as u64)
        };
        let snapshot = serde_json::json!({
            "mode": self.state as u16,
            "modeName": format!("{:?}", self.state),
            "period": period,
            "voters": voters,
            "msInput": self.settings.ms_input,
            "pollActions": self.settings.poll_actions,
            "initialMode": format!("{:?}", Gamemode::from(self.config.initial_state)),
            "polling": self.currentModeOptions().polling,
        });
        let _ = self.bcTx.send(SilEvent::AdminSnapshot(
            protocol::adminMessage("admin-state", snapshot)
        ));
    }

    /// Logs a requested voting period update, treating a zero duration as invalid.
    pub(super) fn logVotePeriod(&self, period: usize) {
        if period == 0 {
            LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::InvalidVotePeriod,
                "Rejected zero voting period", None).emit(&self.logTx);
        } else {
            LogEntry::new(Task::Gameplay, Severity::Info, ErrorCode::PollingUpdated.forGamemode(self.state),
                format!("{:?} polling period updated to {period}", self.state), None).emit(&self.logTx);
        }
    }

    /// Logs the number of events skipped by a lagging broadcast receiver with the current mode's
    /// error code.
    pub(super) fn logMissedMessages(&self, count: u64) {
        LogEntry::new(Task::Gameplay, Severity::Warning, ErrorCode::MissedMessages.forGamemode(self.state),
            format!("{:?} missed {count} broadcast messages", self.state), None).emit(&self.logTx);
    }

    /// Logs closure of the gameplay event stream. The caller determines shutdown behavior.
    pub(super) fn logClosedBroadcast(&self) {
        LogEntry::new(Task::Gameplay, Severity::Error, ErrorCode::RecvClosed.forGamemode(self.state),
            format!("{:?} broadcast channel closed", self.state), None).emit(&self.logTx);
    }

    /// Handles client connection, disconnection, input, and state snapshot requests.
    ///
    /// Returns `true` for a recognized event so the mode can skip further processing; other
    /// events remain available for mode-specific handling.
    pub(super) fn handleCommonEvent(&mut self, event: &SilEvent) -> bool {
        match event {
            SilEvent::ClientConnected(uid) => {
                self.registerVoter(*uid);
                self.publishAdminState();
                true
            }
            SilEvent::ClientDisconnected(uid) => {
                self.removeVoter(*uid);
                self.publishAdminState();
                true
            }
            SilEvent::Input(input)                  => {
                // parse the input and add it to the map
                self.castVote(input.clientId, input.input.as_str().into());
                true
            }
            SilEvent::AdminMessage(AdminAction::RequestState) => {
                self.publishAdminState();
                true
            }
            _ => false,
        }
    }
}


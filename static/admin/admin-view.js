const $ = id => document.getElementById(id);
const text = (id, value) => { $(id).textContent = value; };
const descriptions = {
    Anarchy: "Execute the latest valid input during each interval.",
    Democracy: "Select the most popular input; ties are random.",
    Paused: "Ignore gameplay input until another mode is selected.",
    Sortition: "Select a random ballot, weighted by popularity.",
    Hegemony: "Random selection weighted by squared vote counts.",
    Heterodoxy: "Select the least popular input with at least one vote.",
    Polyarchy: "Random selection weighted inversely by vote count.",
    Isocracy: "Adjust each student's voting power based on their previous success."
};
const buttons = ["B", "Y", "Select", "Start", "Up", "Down", "Left", "Right", "A", "X", "L", "R"];

export class AdminView {
    constructor() {
        this.modes = new Map();
        this.snapshot = null;
        this.lastActiveMode = null;
        this.authenticated = false;
        this.modeDirty = false;
        this.periodDirty = false;
        this.logCount = 0;
        this.noticeTimer = null;
        this.students = null;
        this.studentSort = { key: "id", direction: 1 };
        this.selectedMode = $("mode-select");
        this.periodInput = $("period-input");

        const studentURL = new URL(window.location.href);
        studentURL.port = "42699";
        studentURL.pathname = "/";
        studentURL.search = "";
        studentURL.hash = "";
        this.studentURL = studentURL.href;
        $("client-link").href = this.studentURL;
        $("student-address").href = this.studentURL;
        text("student-address", this.studentURL);
        text("admin-address", window.location.origin);

        document.querySelectorAll("[data-view]").forEach(button => {
            button.addEventListener("click", () => this.openSection(button.dataset.view));
        });
        document.querySelectorAll("[data-sort]").forEach(button => {
            button.addEventListener("click", () => {
                const key = button.dataset.sort;
                this.studentSort = {
                    key,
                    direction: this.studentSort.key === key ? -this.studentSort.direction : 1
                };
                this.renderStudents(this.students);
            });
        });
        this.selectedMode.addEventListener("change", () => {
            this.modeDirty = true;
            this.updateModeDescription();
            this.updateControls();
        });
        this.periodInput.addEventListener("input", () => {
            this.periodDirty = true;
            this.updateControls();
        });
        $("clear-logs").addEventListener("click", () => {
            $("log-list").replaceChildren(this.empty("No messages yet."));
            this.logCount = 0;
        });
        $("copy-address").addEventListener("click", async () => {
            try {
                await navigator.clipboard.writeText(this.studentURL);
                this.notice("Student address copied.");
            } catch {
                const field = document.createElement("textarea");
                field.value = this.studentURL;
                field.style.position = "fixed";
                field.style.opacity = "0";
                document.body.append(field);
                field.select();
                const copied = document.execCommand("copy");
                field.remove();
                this.notice(copied ? "Student address copied." : "Copy the student address from the Network page.", !copied);
            }
        });
    }

    openSection(name) {
        document.querySelectorAll("[data-view]").forEach(button => {
            if (button.dataset.view === name) button.setAttribute("aria-current", "page");
            else button.removeAttribute("aria-current");
        });
        document.querySelectorAll(".view-panel").forEach(panel => { panel.hidden = panel.id !== name; });
    }

    setConnection(status, label) {
        $("connection").dataset.status = status;
        text("connection-label", label);
        text("network-status", label);
    }

    setAuthenticated(authenticated) {
        this.authenticated = authenticated;
        if (!authenticated) {
            this.snapshot = null;
            this.modeDirty = false;
            this.periodDirty = false;
            this.lastActiveMode = null;
            for (const id of ["student-count", "hud-mode", "hud-period", "emulation-input",
                "hold-duration", "cfg-initial", "cfg-poll-actions", "cfg-hold", "cfg-polling"]) text(id, "—");
            text("student-caption", "Awaiting server");
            text("mode-caption", "Awaiting server");
            this.renderStudents(null);
            this.renderPoll([]);
        }
        this.updateControls();
    }

    setModes(modes) {
        if (!Array.isArray(modes)) return;
        const selection = this.selectedMode.value;
        this.modes.clear();
        const placeholder = new Option("Select a gamemode", "");
        placeholder.disabled = true;
        this.selectedMode.replaceChildren(placeholder);
        for (const mode of modes) {
            if (!Number.isInteger(mode.id) || typeof mode.name !== "string") continue;
            this.modes.set(mode.id, mode.name);
            this.selectedMode.add(new Option(mode.name, String(mode.id)));
        }
        const wanted = this.modeDirty && this.modes.has(Number(selection))
            ? selection : this.snapshot ? String(this.snapshot.mode) : "";
        this.selectedMode.value = this.modes.has(Number(wanted)) && wanted !== "" ? wanted : "";
        this.updateModeDescription();
        this.updateControls();
    }

    updateModeDescription() {
        const name = this.selectedMode.value === "" ? null : this.modes.get(Number(this.selectedMode.value));
        text("mode-description", name ? descriptions[name] ?? "Select this gamemode to use its configured voting rules." : "Choose a gamemode.");
    }

    resumeMode() {
        if (this.modes.has(this.lastActiveMode)) return this.lastActiveMode;
        const selected = Number(this.selectedMode.value);
        if (this.selectedMode.value !== "" && this.modes.get(selected) !== "Paused") return selected;
        return null;
    }

    updateControls() {
        const ready = this.authenticated && !!this.snapshot;
        const paused = this.snapshot?.modeName === "Paused";
        const hasModes = this.modes.size > 0;
        const selection = this.selectedMode.value;
        $("mode-select").disabled = !ready || !hasModes;
        $("apply-mode").disabled = !ready || !hasModes || selection === "" || Number(selection) === this.snapshot?.mode;
        $("period-input").disabled = !ready || paused;
        $("apply-period").disabled = !ready || paused || !this.periodInput.checkValidity();
        $("pause-toggle").disabled = !ready || (paused && this.resumeMode() === null) || ![...this.modes.values()].includes("Paused");
        text("pause-toggle", paused ? "Resume session" : "Pause session");
        $("shutdown-server").disabled = !this.authenticated;
    }

    renderSnapshot(snapshot) {
        if (!snapshot || !Number.isInteger(snapshot.mode) || typeof snapshot.modeName !== "string") return;
        const previous = this.snapshot;
        const changed = previous?.mode !== snapshot.mode;
        const paused = snapshot.modeName === "Paused";
        if (!paused) this.lastActiveMode = snapshot.mode;
        this.snapshot = snapshot;
        const voters = Array.isArray(snapshot.voters) ? snapshot.voters : [];
        text("student-count", voters.length);
        text("student-caption", voters.length === 1 ? "1 registered voter" : "Registered voters");
        text("hud-mode", snapshot.modeName);
        text("mode-caption", paused ? "Inputs paused" : "Session running");
        text("hud-period", Number.isFinite(snapshot.period) ? snapshot.period + " ms" : "—");
        text("hold-duration", Number.isFinite(snapshot.msInput) ? snapshot.msInput + " ms" : "—");
        text("cfg-hold", Number.isFinite(snapshot.msInput) ? snapshot.msInput + " ms" : "—");
        text("cfg-initial", snapshot.initialMode ?? "—");
        text("cfg-poll-actions", snapshot.pollActions ?? "—");
        text("cfg-polling", typeof snapshot.polling === "boolean" ? (snapshot.polling ? "Enabled" : "Disabled") : "—");
        if (changed) this.renderPoll([]);
        if (!this.modeDirty || changed || Number(this.selectedMode.value) === snapshot.mode) {
            this.selectedMode.value = this.modes.has(snapshot.mode) ? String(snapshot.mode) : "";
            this.modeDirty = false;
            this.updateModeDescription();
        }
        if (!this.periodDirty || changed || Number(this.periodInput.value) === snapshot.period) {
            this.periodInput.value = Number.isFinite(snapshot.period) ? snapshot.period : "";
            this.periodDirty = false;
        }
        this.renderStudents(voters);
        this.updateControls();
    }

    renderStudents(voters) {
        this.students = voters;
        const { key, direction } = this.studentSort;
        document.querySelectorAll("[data-sort]").forEach(button => {
            const header = button.closest("th");
            if (button.dataset.sort === key) {
                header.setAttribute("aria-sort", direction === 1 ? "ascending" : "descending");
            } else {
                header.removeAttribute("aria-sort");
            }
        });

        const rows = document.createDocumentFragment();
        if (!voters?.length) {
            const row = document.createElement("tr");
            const cell = document.createElement("td");
            cell.colSpan = 4;
            cell.className = "empty-state";
            cell.textContent = voters ? "No students connected." : "Awaiting server state.";
            row.append(cell);
            rows.append(row);
        } else {
            const sorted = [...voters].sort((a, b) => {
                const x = a[key];
                const y = b[key];
                // Empty names stay at the bottom in either direction.
                const xEmpty = x == null || x === "";
                const yEmpty = y == null || y === "";
                if (xEmpty !== yEmpty) return xEmpty ? 1 : -1;
                if (xEmpty && yEmpty) return a.id - b.id;
                const order = (key === "id" || key === "power")
                    ? Number(x) - Number(y)
                    : String(x).localeCompare(String(y), undefined, { sensitivity: "base" });
                return direction * order || a.id - b.id;
            });
            for (const voter of sorted) {
                const row = document.createElement("tr");
                for (const value of [voter.id, voter.registeredName, voter.screenName, voter.power]) {
                    const cell = document.createElement("td");
                    cell.textContent = value == null ? "" : String(value);
                    row.append(cell);
                }
                rows.append(row);
            }
        }
        $("student-list").replaceChildren(rows);
    }

    renderInput(value) {
        if (typeof value !== "string") return;
        text("emulation-input", value.toUpperCase());
    }

    renderPoll(votes) {
        const list = $("poll-list");
        const valid = Array.isArray(votes) ? votes.filter(vote => Number.isInteger(vote.id) && vote.id >= 0 && vote.id < buttons.length && Number.isFinite(vote.count) && vote.count >= 0) : [];
        if (!valid.length) {
            list.replaceChildren(this.empty("Results will appear after the next completed vote."));
            text("poll-status", "Awaiting results");
            return;
        }
        const max = Math.max(1, ...valid.map(vote => vote.count));
        const rows = document.createDocumentFragment();
        valid.forEach((vote, index) => {
            const row = document.createElement("div");
            row.className = "poll-row" + (index === 0 ? " selected" : "");
            const name = document.createElement("span");
            name.className = "poll-name";
            name.textContent = buttons[vote.id].toUpperCase();
            const track = document.createElement("div");
            track.className = "poll-track";
            const fill = document.createElement("div");
            fill.className = "poll-fill";
            fill.style.width = (100 * vote.count / max) + "%";
            track.append(fill);
            const count = document.createElement("span");
            count.className = "poll-count";
            count.textContent = vote.count;
            row.append(name, track, count);
            rows.append(row);
        });
        list.replaceChildren(rows);
        text("poll-status", "Selected: " + buttons[valid[0].id].toUpperCase());
    }

    addLog(level, message) {
        const list = $("log-list");
        if (typeof message !== "string") return;
        if (this.logCount === 0) list.replaceChildren();
        const row = document.createElement("div");
        row.className = "log-row";
        row.dataset.level = String(level);
        for (const [cls, value] of [
            ["log-time", new Date().toLocaleTimeString([], {hour12:false})],
            ["log-level", String(level).toUpperCase()],
            ["log-message", message]
        ]) {
            const item = document.createElement("span");
            item.className = cls;
            item.textContent = value;
            row.append(item);
        }
        list.prepend(row);
        this.logCount++;
        if (this.logCount > 100) { list.lastElementChild.remove(); this.logCount--; }
    }

    showVersion(version) {
        text("version", version);
        text("footer-version", "v" + version);
    }

    empty(message) {
        const p = document.createElement("p");
        p.className = "empty-state";
        p.textContent = message;
        return p;
    }

    notice(message, error = false) {
        const notice = $("notice");
        notice.dataset.error = String(error);
        notice.textContent = message;
        notice.hidden = false;
        clearTimeout(this.noticeTimer);
        this.noticeTimer = setTimeout(() => { notice.hidden = true; }, 5000);
    }
}

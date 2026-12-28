/**
 * @file Presentation layer for the administrator dashboard.
 * Renders server snapshots and poll events, manages local form edits, table sorting, status
 * notices, and navigation. This module does not send WebSocket commands or determine the actual
 * gameplay state.
 */

/**
 * Looks up a required element by its DOM ID.
 * @param {string} id - Element ID.
 * @returns {HTMLElement|null} The matching element.
 */
const $ = id => document.getElementById(id);
/**
 * Updates an element's text without interpreting the value as HTML.
 * @param {string} id - Required element ID.
 * @param {*} value - Text to display.
 */
const text = (id, value) => { $(id).textContent = value; };
/**
 * Display descriptions of mode rules, including intended rules for modes whose server
 * implementations are placeholders.
 */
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
/**
 * RetroPad button names indexed by their numeric protocol IDs.
 */
const buttons = ["B", "Y", "Select", "Start", "Up", "Down", "Left", "Right", "A", "X", "L", "R"];

/**
 * Maintains the administrator dashboard's local presentation state and renders messages received
 * from the server.
 */
export class AdminView {
    /**
     * Initializes the dashboard's DOM references and state, derives the student URL, and
     * registers navigation, sorting, editing, log clearing, and copying handlers.
     */
    constructor() {
        this.modes = new Map();
        this.snapshot = null;
        this.lastActiveMode = null;
        this.authenticated = false;
        // Track unsent edits separately from the server's authoritative snapshot.
        this.modeDirty = false;
        this.periodDirty = false;
        this.logCount = 0;
        this.noticeTimer = null;
        this.students = null;
        this.studentSort = { key: "id", direction: 1 };
        this.selectedMode = $("mode-select");
        this.periodInput = $("period-input");

        // The student service uses a separate port on the same host.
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

    /**
     * Shows the selected section and marks its navigation item as current.
     * @param {string} name - ID of the view panel.
     */
    openSection(name) {
        document.querySelectorAll("[data-view]").forEach(button => {
            if (button.dataset.view === name) button.setAttribute("aria-current", "page");
            else button.removeAttribute("aria-current");
        });
        document.querySelectorAll(".view-panel").forEach(panel => { panel.hidden = panel.id !== name; });
    }

    /**
     * Updates the connection status indicator and network detail label.
     * @param {string} status - CSS status token.
     * @param {string} label - Human-readable connection state.
     */
    setConnection(status, label) {
        $("connection").dataset.status = status;
        text("connection-label", label);
        text("network-status", label);
    }

    /**
     * Updates authentication state, resets the displayed session on disconnect, and updates
     * available controls.
     * @param {boolean} authenticated - Whether this connection is authenticated.
     */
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
            this.showUpdate(null);
        }
        this.updateControls();
    }

    /**
     * Replaces the available mode list with the server-provided registry, retaining a
     * still-valid unapplied selection when possible.
     * @param {{id: number, name: string}[]} modes - Mode IDs and labels.
     */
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
            if (mode.name !== "Paused") {
                this.selectedMode.add(new Option(mode.name, String(mode.id)));
            }
        }
        const wanted = this.modeDirty && this.modes.has(Number(selection))
            ? selection : this.snapshot ? String(this.snapshot.mode) : "";
        this.selectedMode.value = this.modes.has(Number(wanted)) && wanted !== "" ? wanted : "";
        this.updateModeDescription();
        this.updateControls();
    }

    /**
     * Displays the description associated with the currently selected mode, or a prompt when no
     * mode is selected.
     */
    updateModeDescription() {
        const name = this.selectedMode.value === "" ? null : this.modes.get(Number(this.selectedMode.value));
        text("mode-description", name ? descriptions[name] ?? "Select this gamemode to use its configured voting rules." : "Choose a gamemode.");
    }

    /**
     * Finds a mode to restore after Paused, preferring the remembered active mode and falling
     * back to a valid non-Paused selection.
     * @returns {number|null} Mode ID to request, or null if none is available.
     */
    resumeMode() {
        if (this.modes.has(this.lastActiveMode)) return this.lastActiveMode;
        const selected = Number(this.selectedMode.value);
        if (this.selectedMode.value !== "" && this.modes.get(selected) !== "Paused") return selected;
        return null;
    }

    /**
     * Enables commands only when authentication and required state are available, and updates
     * the pause/resume label.
     */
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
        text("pause-toggle", paused ? "Resume Session" : "Pause Session");
        $("shutdown-server").disabled = !this.authenticated;
    }

    /**
     * Renders a fresh authoritative runtime snapshot, including mode, voting period, voter
     * count, and configuration fields.
     * Preserves pending local edits until the server confirms them or the active mode changes.
     * @param {Object} snapshot - The server's admin-state payload.
     */
    renderSnapshot(snapshot) {
        if (!snapshot || !Number.isInteger(snapshot.mode) || typeof snapshot.modeName !== "string") return;
        const previous = this.snapshot;
        // A mode change invalidates old poll results and any pending form edits.
        const changed = previous?.mode !== snapshot.mode;
        const paused = snapshot.modeName === "Paused";
        if (!paused) this.lastActiveMode = snapshot.mode;
        this.snapshot = snapshot;
        const voters = Array.isArray(snapshot.voters) ? snapshot.voters : [];
        text("student-count", voters.length);
        text("student-caption", voters.length === 1 ? "1 registered voter" : "Registered Voters");
        text("hud-mode", snapshot.modeName);
        text("mode-caption", paused ? "Inputs Paused" : "Session Running");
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

    /**
     * Renders the current voter registry using the selected sort column and direction. Empty
     * values always sort last; IDs break ties.
     * @param {{id: number, power: number, registeredName?: string, screenName?: string}[]|null} voters - Voter records, or null before receiving state.
     */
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

    /**
     * Displays the last selected controller input.
     * @param {string} value - Button label provided by the server.
     */
    renderInput(value) {
        if (typeof value !== "string") return;
        text("emulation-input", value.toUpperCase());
    }

    /**
     * Renders valid poll entries in server order, marking the first entry as the selected input.
     * Bar widths are normalized to the largest displayed count.
     * @param {{id: number, count: number}[]} votes - Button IDs and vote counts.
     */
    renderPoll(votes) {
        const list = $("poll-list");
        const valid = Array.isArray(votes) ? votes.filter(vote => Number.isInteger(vote.id) && vote.id >= 0 && vote.id < buttons.length && Number.isFinite(vote.count) && vote.count >= 0) : [];
        if (!valid.length) {
            list.replaceChildren(this.empty("Results will appear after the next completed vote."));
            text("poll-status", "Awaiting results");
            return;
        }
        // Prevent a division by zero while scaling bars relative to the largest shown count.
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

    /**
     * Prepends a live diagnostic entry and retains at most 100 entries in the browser.
     * Timestamps reflect browser receipt time, not persistent log timestamps.
     * @param {string} level - Severity label.
     * @param {string} message - Diagnostic text.
     */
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

    /**
     * Displays the server version in the dashboard and footer.
     * @param {string} version - Server package version.
     */
    showVersion(version) {
        text("version", version);
        text("footer-version", "v" + version);
    }

    /**
     * Marks the About icon and shows the newer release version above the repository details.
     * A null version clears the notification; it never changes the selected section.
     * @param {string|null} version - Available release tag, or null.
     */
    showUpdate(version) {
        const about = document.querySelector('[data-view="about"]');
        about.classList.toggle("update-available", Boolean(version));
        if (version) {
            about.setAttribute("aria-label", "About — new version available");
            about.title = "New version available: " + version;
        } else {
            about.removeAttribute("aria-label");
            about.removeAttribute("title");
        }
        text("update-version", version ? "A new version of Silima is available: " + version + "." : "");
        $("update-notice").hidden = !version;
    }

    /**
     * Creates a placeholder node for an empty dashboard panel.
     * @param {string} message - Text to display.
     * @returns {HTMLParagraphElement} Placeholder element.
     */
    empty(message) {
        const p = document.createElement("p");
        p.className = "empty-state";
        p.textContent = message;
        return p;
    }

    /**
     * Shows a temporary notification for five seconds, replacing any previously scheduled
     * dismissal.
     * @param {string} message - Notification text.
     * @param {boolean} [error=false] - Whether to use error styling.
     */
    notice(message, error = false) {
        const notice = $("notice");
        notice.dataset.error = String(error);
        notice.textContent = message;
        notice.hidden = false;
        clearTimeout(this.noticeTimer);
        this.noticeTimer = setTimeout(() => { notice.hidden = true; }, 5000);
    }
}

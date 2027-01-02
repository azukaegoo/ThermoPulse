
const deviceId = new URLSearchParams(
    window.location.search
).get("device");

const isDemo = deviceId === "demo";

const startButton = document.getElementById("start-session");
const stopButton = document.getElementById("stop-session");

const sessionStatus = document.getElementById("session-status");
const sessionDuration = document.getElementById("session-duration");
const connectionStatus = document.getElementById("connection-status");
const sourceNotice = document.getElementById("source-notice");

let timer = null;
let startTime = 0;
let lastEnvironmentReading = -2;

let ecgData = [];
let environmentData = [];

const HEART_RATE = 76;


// Configure the selected device

if (isDemo) {
    document.getElementById("device-name").textContent =
        "Demo Device";

    connectionStatus.textContent = "Simulation";

    sourceNotice.textContent =
        "Simulated readings — no real sensor is connected.";

    document.getElementById("ecg-description").textContent =
        "Synthetic ECG signal (arbitrary units)";

    startButton.disabled = typeof d3 === "undefined";

    if (typeof d3 === "undefined") {
        sourceNotice.textContent = "D3 could not be loaded.";
    }
}

function setHardwareBadge(id, text, tone) {
    const element = document.getElementById(id);

    const styles = {
        success: "bg-green-100 text-green-700",
        danger: "bg-red-100 text-red-700",
        warning: "bg-amber-100 text-amber-800",
        neutral: "bg-slate-100 text-slate-600"
    };

    element.textContent = text;

    if (id === "hardware-connection-status") {
        connectionStatus.textContent = text;
    }

    element.className =
        "inline-block rounded-full px-3 py-1 " +
        "text-xs font-medium " +
        (styles[tone] || styles.neutral);
}

function displaySensorStatus(id, available) {
    if (available === true) {
        setHardwareBadge(id, "Available", "success");
    } else if (available === false) {
        setHardwareBadge(id, "Unavailable", "neutral");
    } else {
        setHardwareBadge(id, "Unknown", "neutral");
    }
}

let refreshingHardwareStatus = false;

async function refreshHardwareStatus() {
    if (
        isDemo ||
        !deviceId ||
        document.hidden ||
        refreshingHardwareStatus
    ) {
        return;
    }

    refreshingHardwareStatus = true;

    try {
        const response = await fetch(
            `/api/devices/${encodeURIComponent(deviceId)}`,
            {
                credentials: "same-origin",
                cache: "no-store"
            }
        );

        if (response.status === 401) {
            window.location.replace("/");
            return;
        }

        if (!response.ok) {
            showUnknownHardwareStatus();
            return;
        }

        const device = await response.json();

        switch (device.connection_status) {
            case "online":
                setHardwareBadge(
                    "hardware-connection-status",
                    "Online", "success"
                );
                break;

            case "offline":
                setHardwareBadge(
                    "hardware-connection-status",
                    "Offline", "danger"
                );
                break;

            default:
                setHardwareBadge(
                    "hardware-connection-status",
                    "Not connected", "neutral"
                );
        }

        const sensors = device.connection_status === "online"
            ? device.sensors
            : {};

        hardwareReady =
            device.connection_status === "online" &&
            (
                sensors?.temperature === true ||
                sensors?.humidity === true ||
                sensors?.ecg === true
            );

        updateRealSessionButtons();

        document.getElementById("device-name").textContent =
            device.name;

        displaySensorStatus(
            "hardware-temperature-status",
            sensors?.temperature
        );

        displaySensorStatus(
            "hardware-humidity-status",
            sensors?.humidity
        );

        displaySensorStatus(
            "hardware-ecg-status",
            sensors?.ecg
        );

    } catch (error) {
        showUnknownHardwareStatus();

    } finally {
        refreshingHardwareStatus = false;
    }
}

function showUnknownHardwareStatus() {

    hardwareReady = false;

    updateRealSessionButtons();

    setHardwareBadge(
        "hardware-connection-status",
        "Status unavailable",
        "warning"
    );

    displaySensorStatus(
        "hardware-temperature-status",
        null
    );

    displaySensorStatus(
        "hardware-humidity-status",
        null
    );

    displaySensorStatus(
        "hardware-ecg-status",
        null
    );
}

// Real monitoring session state
let hardwareReady = false;
let activeSession = null;
let sessionKnown = false;
let sessionBusy = false;
let liveSocket = null;
let reconnectTimer = null;

// Update real session controls
function updateRealSessionButtons() {
    if (isDemo) {
        return;
    }

    startButton.disabled =
        sessionBusy ||
        !sessionKnown ||
        !hardwareReady ||
        activeSession !== null;

    stopButton.disabled =
        sessionBusy ||
        !sessionKnown ||
        activeSession === null;
}

// Communicate with the session API
async function sessionRequest(uri, method = "GET") {
    const response = await fetch(uri, {
        method: method,
        credentials: "same-origin",
        cache: "no-store"
    });

    if (response.status === 401) {
        window.location.replace("/");
        throw new Error("Authentication required.");
    }

    if (!response.ok) {
        throw new Error(
            await response.text() || "Session request failed."
        );
    }

    return response.json();
}

// Update real session duration
function updateRealSessionDuration() {
    if (!activeSession) {
        return;
    }

    const elapsed = Math.max(
        0,
        (Date.now() - Date.parse(activeSession.started_at)) / 1000
    );

    sessionDuration.textContent = formatDuration(elapsed);
}

function applyEnvironmentReadings(readings, session) {
    if (activeSession?.id !== session.id) {
        return;
    }

    const startedAt = Date.parse(session.started_at);

    const merged = new Map(
        environmentData.map(item => [
            item.timestamp, item
        ])
    );

    for (const reading of readings) {
        const time = (
            Date.parse(reading.timestamp) - startedAt
        ) / 1000;

        if (!Number.isFinite(time) || time < 0) {
            continue;
        }

        merged.set(reading.timestamp, {
            timestamp: reading.timestamp,
            time: time,
            temperature: reading.temperature,
            humidity: reading.humidity
        });
    }

    const ordered = [...merged.values()]
        .sort((a, b) => a.time - b.time);

    const elapsed = Math.max(
        0,
        (Date.now() - startedAt) / 1000,
        ordered.at(-1)?.time ?? 0
    );

    // Retain the last two minutes for the chart
    environmentData = ordered.filter(
        item => item.time >= elapsed - 120
    );

    const latest = environmentData.at(-1);

    document.getElementById("temperature").textContent =
        Number.isFinite(latest?.temperature)
            ? latest.temperature.toFixed(1)
            : "--";

    document.getElementById("humidity").textContent =
        Number.isFinite(latest?.humidity)
            ? latest.humidity.toFixed(1)
            : "--";

    if (typeof d3 !== "undefined") {
        renderEnvironment(elapsed);
    }
}

// Display the current monitoring session
function renderRealSession(session) {
    const sessionChanged =
        activeSession?.id !== session?.id;

    clearInterval(timer);
    timer = null;

    if (sessionChanged) {
        disconnectLiveSocket();
    }

    activeSession = session;
    sessionKnown = true;

    if (session) {
        sessionStatus.textContent = "Running";

        if (sessionChanged) {
            environmentData = [];

            document.getElementById("temperature").textContent = "--";
            document.getElementById("humidity").textContent = "--";
        }

        updateRealSessionDuration();

        timer = setInterval(
            updateRealSessionDuration,
            1000
        );

        connectLiveSocket(session);

    } else {
        disconnectLiveSocket();

        sessionStatus.textContent = "Ready";
        sessionDuration.textContent = "00:00:00";
    }

    updateRealSessionButtons();
}

function disconnectLiveSocket() {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;

    const socket = liveSocket;
    liveSocket = null;

    if (socket) {
        socket.close();
    }
}

function scheduleLiveReconnect(session) {
    if (reconnectTimer !== null) {
        return;
    }

    reconnectTimer = setTimeout(async () => {
        reconnectTimer = null;

        if (activeSession?.id !== session.id || liveSocket) {
            return;
        }

        await loadActiveSession();

        if (activeSession?.id === session.id && !liveSocket) {
            scheduleLiveReconnect(session);
        }
    }, 2000);
}

function connectLiveSocket(session) {
    if (isDemo || liveSocket || activeSession?.id !== session.id) {
        return;
    }

    clearTimeout(reconnectTimer);
    reconnectTimer = null;

    const protocol = location.protocol === "https:"
        ? "wss:" : "ws:";

    const socket = new WebSocket(
        `${protocol}//${location.host}/api/sessions/${session.id}/live`
    );

    liveSocket = socket;

    sourceNotice.textContent = "Connecting to live sensor stream...";

    socket.onopen = async () => {
        if (liveSocket !== socket) {
            return;
        }

        sourceNotice.textContent = "Live sensor stream connected.";

        // Retrieve recent stored measurements once
        try {
            const readings = await sessionRequest(
                `/api/sessions/${session.id}/readings/environment`
            );

            if (liveSocket === socket) {
                applyEnvironmentReadings(readings, session);
            }

        } catch (error) {
            console.error("Unable to load previous readings:", error);
        }
    };

    socket.onmessage = event => {
        if (liveSocket !== socket) {
            return;
        }

        try {
            const reading = JSON.parse(event.data);

            if (
                reading.type === "environment_reading" &&
                reading.session_id === session.id
            ) {
                applyEnvironmentReadings([reading], session);
            }

        } catch (error) {
            console.error("Invalid live measurement:", error);
        }
    };

    socket.onclose = () => {
        if (liveSocket !== socket) {
            return;
        }

        liveSocket = null;

        if (activeSession?.id === session.id) {
            sourceNotice.textContent =
                "Live stream disconnected. Reconnecting...";

            scheduleLiveReconnect(session);
        }
    };
}

// Retrieve active session after loading the dashboard
async function loadActiveSession() {
    if (isDemo || !deviceId || sessionBusy) {
        return;
    }

    sessionBusy = true;
    updateRealSessionButtons();

    try {
        const session = await sessionRequest(
            `/api/devices/${encodeURIComponent(deviceId)}/sessions/active`
        );

        renderRealSession(session);

    } catch (error) {
        sessionKnown = false;
        sessionStatus.textContent = "Status unavailable";

    } finally {
        sessionBusy = false;
        updateRealSessionButtons();
    }
}

// Start real monitoring session
async function startRealSession() {
    if (
        !hardwareReady ||
        !sessionKnown ||
        activeSession ||
        sessionBusy
    ) {
        return;
    }

    sessionBusy = true;
    updateRealSessionButtons();

    try {
        const session = await sessionRequest(
            `/api/devices/${encodeURIComponent(deviceId)}/sessions`,
            "POST"
        );

        renderRealSession(session);

    } catch (error) {
        sourceNotice.textContent = error.message;
        sessionKnown = false;

    } finally {
        sessionBusy = false;
        updateRealSessionButtons();

        if (!sessionKnown) {
            void loadActiveSession();
        }
    }
}

// Stop real monitoring session
async function stopRealSession() {
    if (!activeSession || sessionBusy) {
        return;
    }

    sessionBusy = true;
    updateRealSessionButtons();

    try {
        const session = await sessionRequest(
            `/api/sessions/${activeSession.id}/stop`,
            "POST"
        );

        renderRealSession(null);

        sessionStatus.textContent = "Stopped";

        const elapsed = Math.max(
            0,
            (
                Date.parse(session.ended_at) -
                Date.parse(session.started_at)
            ) / 1000
        );

        sessionDuration.textContent = formatDuration(elapsed);

        sourceNotice.textContent =
            "Monitoring session ended.";

    } catch (error) {
        sourceNotice.textContent = error.message;
        sessionKnown = false;

    } finally {
        sessionBusy = false;
        updateRealSessionButtons();

        if (!sessionKnown) {
            void loadActiveSession();
        }
    }
}

// Initialize hardware status
if (isDemo) {
    setHardwareBadge(
        "hardware-connection-status",
        "Simulation",
        "warning"
    );

    [
        "hardware-temperature-status",
        "hardware-humidity-status",
        "hardware-ecg-status"
    ].forEach(id => {
        setHardwareBadge(id, "Simulated", "warning");
    });

} else {
    startButton.disabled = true;
    stopButton.disabled = true;

    sourceNotice.textContent =
        "Physical monitoring device.";

    void refreshHardwareStatus();
    void loadActiveSession();

    window.setInterval(refreshHardwareStatus, 5000);

    document.addEventListener("visibilitychange", () => {
        if (!document.hidden) {
            void refreshHardwareStatus();
            void loadActiveSession();
        }
    });

    window.addEventListener("pageshow", () => {
        void loadActiveSession();
    });
}

// Format session duration

function formatDuration(seconds) {
    return new Date(Math.floor(seconds) * 1000)
        .toISOString()
        .substring(11, 19);
}


// Generate a synthetic ECG signal

function generateECG(time) {
    const period = 60 / HEART_RATE;
    const phase = (time % period) / period;

    function peak(center, width, amplitude) {
        return amplitude *
            Math.exp(-Math.pow((phase - center) / width, 2));
    }

    return (
        peak(0.15, 0.04, 0.12) +
        peak(0.32, 0.02, -0.15) +
        peak(0.36, 0.015, 1.10) +
        peak(0.40, 0.025, -0.28) +
        peak(0.65, 0.08, 0.25)
    );
}


// Create synthetic environmental readings

function generateEnvironment(time) {
    return {
        time: time,

        temperature:
            26 + Math.sin(time / 15) * 1.2,

        humidity:
            48 + Math.cos(time / 20) * 3
    };
}


// D3 line chart

function drawChart(selector, data, options) {
    const width = 900;
    const height = 260;

    const margin = {
        top: 20,
        right: 65,
        bottom: 45,
        left: 65
    };

    const svg = d3.select(selector)
        .attr("viewBox", `0 0 ${width} ${height}`);

    svg.selectAll("*").remove();

    const chartWidth = width - margin.left - margin.right;
    const chartHeight = height - margin.top - margin.bottom;

    const chart = svg.append("g")
        .attr(
            "transform",
            `translate(${margin.left},${margin.top})`
        );

    const x = d3.scaleLinear()
        .domain(options.xDomain)
        .range([0, chartWidth]);

    const y = d3.scaleLinear()
        .domain(options.yDomain)
        .range([chartHeight, 0]);

    // Horizontal grid lines
    chart.append("g")
        .attr("color", "#e2e8f0")
        .call(
            d3.axisLeft(y)
                .ticks(5)
                .tickSize(-chartWidth)
                .tickFormat("")
        )
        .call(group => group.select(".domain").remove());

    // X-axis
    chart.append("g")
        .attr("transform", `translate(0,${chartHeight})`)
        .call(d3.axisBottom(x).ticks(6));

    // Left Y-axis
    chart.append("g")
        .attr("color", options.leftColor)
        .call(d3.axisLeft(y).ticks(5));

    let secondaryY = null;

    // Right Y-axis for humidity
    if (options.rightDomain) {
        secondaryY = d3.scaleLinear()
            .domain(options.rightDomain)
            .range([chartHeight, 0]);

        chart.append("g")
            .attr("color", "#2563eb")
            .attr("transform", `translate(${chartWidth},0)`)
            .call(d3.axisRight(secondaryY).ticks(5));
    }

    // Draw each data series
    options.series.forEach(series => {
        const scale = series.rightAxis ? secondaryY : y;

        const line = d3.line()
            .defined(reading =>
                Number.isFinite(reading.time) &&
                Number.isFinite(reading[series.key])
            )
            .x(reading => x(reading.time))
            .y(reading => scale(reading[series.key]));

        chart.append("path")
            .datum(data)
            .attr("fill", "none")
            .attr("stroke", series.color)
            .attr("stroke-width", 2)
            .attr("d", line);
    });

    // X-axis label
    svg.append("text")
        .attr("x", width / 2)
        .attr("y", height - 5)
        .attr("text-anchor", "middle")
        .attr("font-size", 12)
        .attr("fill", "#64748b")
        .text("Time (seconds)");
}


// Render ECG

function renderECG(elapsed) {
    const windowSize = 6;
    const firstSample = Math.max(0, Math.floor(
        (elapsed - windowSize) * 100
    ));

    const lastSample = Math.floor(elapsed * 100);

    ecgData = [];

    for (let i = firstSample; i <= lastSample; i++) {
        const time = i / 100;

        ecgData.push({
            time: time,
            signal: generateECG(time)
        });
    }

    drawChart("#ecg-chart", ecgData, {
        xDomain: [
            Math.max(0, elapsed - windowSize),
            Math.max(windowSize, elapsed)
        ],

        yDomain: [-0.5, 1.3],
        leftColor: "#0f766e",

        series: [
            {
                key: "signal",
                color: "#0f766e"
            }
        ]
    });
}


// Render temperature and humidity

function renderEnvironment(elapsed) {
    drawChart("#environment-chart", environmentData, {
        xDomain: [
            Math.max(0, elapsed - 120),
            Math.max(120, elapsed)
        ],

        yDomain: [15, 40],
        rightDomain: [0, 100],
        leftColor: "#ea580c",

        series: [
            {
                key: "temperature",
                color: "#ea580c"
            },
            {
                key: "humidity",
                color: "#2563eb",
                rightAxis: true
            }
        ]
    });
}


// Update the live dashboard

function updateDashboard() {
    const elapsed = (performance.now() - startTime) / 1000;

    sessionDuration.textContent = formatDuration(elapsed);

    document.getElementById("heart-rate").textContent =
        HEART_RATE;

    renderECG(elapsed);

    // Environmental readings every two seconds
    if (elapsed - lastEnvironmentReading >= 2) {
        const reading = generateEnvironment(elapsed);

        environmentData.push(reading);

        environmentData = environmentData.filter(
            item => item.time >= elapsed - 120
        );

        document.getElementById("temperature").textContent =
            reading.temperature.toFixed(1);

        document.getElementById("humidity").textContent =
            reading.humidity.toFixed(1);

        renderEnvironment(elapsed);

        lastEnvironmentReading = elapsed;
    }
}


// Start session

function startSession() {
    if (!isDemo || timer !== null ||
        typeof d3 === "undefined") {
        return;
    }

    ecgData = [];
    environmentData = [];

    startTime = performance.now();

    lastEnvironmentReading = -2;

    sessionStatus.textContent = "Running";

    startButton.disabled = true;
    stopButton.disabled = false;

    updateDashboard();

    timer = setInterval(updateDashboard, 100);
}


// Stop session

function stopSession() {
    clearInterval(timer);

    timer = null;

    sessionStatus.textContent = "Stopped";

    startButton.disabled = false;
    stopButton.disabled = true;
}


// Event listeners

startButton.addEventListener("click", () => {
    if (isDemo) {
        startSession();
    } else {
        void startRealSession();
    }
});

stopButton.addEventListener("click", () => {
    if (isDemo) {
        stopSession();
    } else {
        void stopRealSession();
    }
});

window.addEventListener("pagehide", () => {
    clearInterval(timer);
    disconnectLiveSocket();
});
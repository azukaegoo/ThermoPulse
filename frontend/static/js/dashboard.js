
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

startButton.addEventListener("click", startSession);
stopButton.addEventListener("click", stopSession);

window.addEventListener("pagehide", () => {
    clearInterval(timer);
});

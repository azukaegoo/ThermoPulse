(() => {
    const deviceModal = document.getElementById("device-modal");
    const deviceForm = document.getElementById("add-device-form");
    const deviceMessage = document.getElementById("device-message");

    const addDeviceBtn = document.getElementById("add-device-btn");
    const closeDeviceModal = document.getElementById("close-device-modal");

    const deviceList = document.getElementById("device-list");
    const emptyState = document.getElementById("empty-state");
    const dashboardLink = document.getElementById("dashboard-link");

    const submitButton = deviceForm.querySelector('button[type="submit"]');

    // Display error messages
    function showMessage(text) {
        deviceMessage.textContent = text;
        deviceMessage.classList.remove("hidden");
        deviceMessage.classList.add("text-red-600");
    }

    // Clear messages
    function clearMessage() {
        deviceMessage.textContent = "";
        deviceMessage.classList.add("hidden");
    }

    // Open device registration modal
    addDeviceBtn.addEventListener("click", () => {
        deviceForm.reset();
        clearMessage();

        deviceModal.showModal();
        document.getElementById("device-name").focus();
    });

    // Close modal
    closeDeviceModal.addEventListener("click", () => {
        deviceModal.close();
    });

    // Reset form when modal closes
    deviceModal.addEventListener("close", () => {
        deviceForm.reset();
        clearMessage();
    });

    // Generate dashboard URL
    function dashboardUrl(deviceId) {
        return `/dashboard.html?device=${encodeURIComponent(deviceId)}`;
    }

    // Create a registered device card
    function createDeviceCard(device) {
        const card = document.createElement("article");

        card.className =
            "rounded-xl border border-slate-200 bg-white p-6";

        const name = document.createElement("h3");

        name.className = "text-lg font-semibold";
        name.textContent = device.name;

        const deviceId = document.createElement("p");

        deviceId.className = "mt-1 text-sm text-slate-500";
        deviceId.textContent = `Device ID: ${device.id}`;

        const status = document.createElement("span");

        status.className =
            "mt-4 inline-block rounded-full bg-slate-100 " +
            "px-3 py-1 text-xs font-medium text-slate-600";

        status.textContent = "Connection not verified";

        const dashboard = document.createElement("a");

        dashboard.href = dashboardUrl(device.id);

        dashboard.className =
            "mt-6 block rounded-lg bg-teal-700 px-4 py-3 " +
            "text-center font-semibold text-white hover:bg-teal-800";

        dashboard.textContent = "Open Dashboard";

        card.append(name, deviceId, status, dashboard);

        return card;
    }

    // Retrieve registered devices
    async function loadDevices() {
        try {
            const response = await fetch("/api/devices", {
                credentials: "same-origin",
                cache: "no-store"
            });

            if (response.status === 401) {
                window.location.replace("/");
                return;
            }

            if (!response.ok) {
                throw new Error("Unable to retrieve devices.");
            }

            const devices = await response.json();

            deviceList.replaceChildren();

            // No registered devices
            if (devices.length === 0) {
                deviceList.appendChild(emptyState);

                emptyState.classList.remove("hidden");

                dashboardLink.href = dashboardUrl("demo");

                return;
            }

            // Display registered devices
            devices.forEach(device => {
                deviceList.appendChild(createDeviceCard(device));
            });

            // Default dashboard navigation
            dashboardLink.href = dashboardUrl(devices[0].id);

        } catch (error) {
            const errorMessage = document.createElement("p");

            errorMessage.className =
                "col-span-full rounded-lg bg-red-50 p-4 text-red-600";

            errorMessage.textContent =
                "Unable to load registered devices. Please try again.";

            deviceList.replaceChildren(errorMessage);
        }
    }

    // Register a new device
    deviceForm.addEventListener("submit", async event => {
        event.preventDefault();

        if (submitButton.disabled) {
            return;
        }

        clearMessage();

        const payload = {
            name: document.getElementById("device-name").value.trim(),
            device_id: document.getElementById("device-id").value.trim(),
            pairing_code: document.getElementById("pairing-code").value
        };

        submitButton.disabled = true;
        submitButton.textContent = "Registering...";

        try {
            const response = await fetch("/api/devices", {
                method: "POST",
                credentials: "same-origin",
                headers: {
                    "Content-Type": "application/json"
                },
                body: JSON.stringify(payload)
            });

            switch (response.status) {
                case 201:
                    deviceModal.close();
                    await loadDevices();
                    break;

                case 400:
                case 422:
                    showMessage("Please provide valid device details.");
                    break;

                case 401:
                    window.location.replace("/");
                    break;

                case 403:
                    showMessage("Invalid device ID or pairing code.");
                    break;

                case 409:
                    showMessage("This device is already registered.");
                    break;

                case 503:
                    showMessage("Device pairing is not configured.");
                    break;

                default:
                    showMessage("Registration failed. Please try again.");
            }

        } catch (error) {
            showMessage("Unable to connect to the server.");
        } finally {
            submitButton.disabled = false;
            submitButton.textContent = "Add Device";

            document.getElementById("pairing-code").value = "";
        }
    });

    // Load devices when the page is opened
    window.addEventListener("pageshow", loadDevices);
})();
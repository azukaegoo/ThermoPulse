
const deviceModal = document.getElementById("device-modal");
const deviceForm = document.getElementById("add-device-form");
const deviceMessage = document.getElementById("device-message");


// Open device registration modal
document.getElementById("add-device-btn")
    .addEventListener("click", () => {
        deviceMessage.textContent = "";
        deviceMessage.classList.add("hidden");

        deviceModal.showModal();
        document.getElementById("device-name").focus();
    });


// Close modal
document.getElementById("close-device-modal")
    .addEventListener("click", () => {
        deviceModal.close();
    });


// Reset form when modal closes
deviceModal.addEventListener("close", () => {
    deviceForm.reset();
    deviceMessage.textContent = "";
    deviceMessage.classList.add("hidden");
});


// Temporary device registration demonstration
deviceForm.addEventListener("submit", event => {
    event.preventDefault();

    deviceMessage.textContent =
        "Device pairing will be available when the backend is connected. "
        + "No device has been registered.";

    deviceMessage.classList.remove("hidden");
    deviceMessage.classList.add("text-teal-700");
});

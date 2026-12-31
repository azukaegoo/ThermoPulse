
const authModal = document.getElementById("auth-modal");
const authTitle = document.getElementById("auth-title");
const authMessage = document.getElementById("auth-message");

const loginSection = document.getElementById("login-section");
const registerSection = document.getElementById("register-section");

const loginForm = document.getElementById("login-form");
const registerForm = document.getElementById("register-form");


// Clear feedback
function clearMessage() {
    authMessage.textContent = "";
    authMessage.classList.add("hidden");
}


// Display feedback
function showMessage(message, isError = false) {
    authMessage.textContent = message;

    authMessage.classList.remove(
        "hidden",
        "text-red-600",
        "text-teal-700"
    );

    authMessage.classList.add(
        isError ? "text-red-600" : "text-teal-700"
    );
}


// Open and switch authentication forms
function openAuthModal(mode) {
    clearMessage();

    const isLogin = mode === "login";

    authTitle.textContent = isLogin
        ? "Login"
        : "Create account";

    loginSection.classList.toggle("hidden", !isLogin);
    registerSection.classList.toggle("hidden", isLogin);

    if (!authModal.open) {
        authModal.showModal();
    }

    document.getElementById(
        isLogin ? "login-email" : "register-name"
    ).focus();
}


// Landing page buttons
document.getElementById("login-btn")
    .addEventListener("click", () => openAuthModal("login"));

document.getElementById("register-btn")
    .addEventListener("click", () => openAuthModal("register"));


// Switch between forms
document.getElementById("switch-to-register")
    .addEventListener("click", () => openAuthModal("register"));

document.getElementById("switch-to-login")
    .addEventListener("click", () => openAuthModal("login"));


// Close modal
document.getElementById("close-modal")
    .addEventListener("click", () => authModal.close());

authModal.addEventListener("close", () => {
    loginForm.reset();
    registerForm.reset();
    clearMessage();
});


// Registration validation
async function postAuth(endpoint, data) {
    const response = await fetch(`/api/auth/${endpoint}`, {
        method: "POST",
        credentials: "same-origin",
        headers: {
            "Content-Type": "application/json"
        },
        body: JSON.stringify(data)
    });

    if (!response.ok) {
        const message = await response.text();

        if ([400, 401, 409].includes(response.status)) {
            throw new Error(message || "Authentication failed.");
        }

        throw new Error("Unable to complete the request. Please try again.");
    }

    return response;
}
//registration
registerForm.addEventListener("submit", async event => {
    event.preventDefault();
    clearMessage();

    const name = document.getElementById("register-name").value.trim();
    const email = document.getElementById("register-email").value.trim();

    const password = document.getElementById("register-password").value;
    const confirmPassword = document.getElementById("confirm-password").value;

    if (password !== confirmPassword) {
        showMessage("Passwords do not match.", true);
        return;
    }

    const submitButton = registerForm.querySelector('button[type="submit"]');

    submitButton.disabled = true;

    try {
        await postAuth("register", {
            name,
            email,
            password
        });

        registerForm.reset();

        openAuthModal("login");

        document.getElementById("login-email").value = email;

        showMessage("Account created successfully. Please log in.");

    } catch (error) {
        showMessage(error.message, true);

    } finally {
        submitButton.disabled = false;
    }
});

//login
loginForm.addEventListener("submit", async event => {
    event.preventDefault();
    clearMessage();

    const email = document.getElementById("login-email").value.trim();
    const password = document.getElementById("login-password").value;

    const submitButton = loginForm.querySelector('button[type="submit"]');

    submitButton.disabled = true;

    try {
        await postAuth("login", {
            email,
            password
        });

        loginForm.reset();

        window.location.href = "/devices.html";

    } catch (error) {
        showMessage(error.message, true);

    } finally {
        submitButton.disabled = false;
    }
});

window.addEventListener("pageshow", async () => {
    try {
        const response = await fetch("/api/auth/me", {
            credentials: "same-origin",
            cache: "no-store"
        });

        if (response.ok) {
            window.location.replace("/devices.html");
        }

    } catch (error) {
        console.error("Session check failed.");
    }
});
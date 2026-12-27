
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
registerForm.addEventListener("submit", event => {
    event.preventDefault();

    const email = document.getElementById("register-email").value;

    const password = document.getElementById("register-password").value;
    const confirmPassword = document.getElementById("confirm-password").value;

    if (password !== confirmPassword) {
        showMessage("Passwords do not match.", true);
        return;
    }

    registerForm.reset();

    openAuthModal("login");

    document.getElementById("login-email").value = email;

    showMessage(
        "Demo: registration validated. No account has been created."
    );
});


// Login placeholder
loginForm.addEventListener("submit", event => {
    event.preventDefault();

    showMessage(
        "Authentication will be available when the backend is connected."
    );
});

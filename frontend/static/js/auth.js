async function checkSession() {
    try {
        const response = await fetch("/api/auth/me", {
            credentials: "same-origin",
            cache: "no-store"
        });

        if (response.status === 401) {
            window.location.replace("/");
            return;
        }

        if (!response.ok) {
            throw new Error("Unable to verify session.");
        }

    } catch (error) {
        alert("Unable to verify your session. Please try again.");
        window.location.replace("/");
    }
}

async function signOut() {
    try {
        const response = await fetch("/api/auth/logout", {
            method: "POST",
            credentials: "same-origin"
        });

        if (response.ok || response.status === 401) {
            window.location.replace("/");
        } else {
            throw new Error("Sign out failed.");
        }

    } catch (error) {
        alert("Unable to sign out. Please try again.");
    }
}

document.getElementById("logout-btn")
    .addEventListener("click", signOut);

// Also checks the session when returning through browser history
window.addEventListener("pageshow", checkSession);
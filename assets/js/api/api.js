async function request(route, options = {}) {
    try {
        const response = await fetch(route, { ...options });
        const data = await response.json().catch(() => null);
        return { status: response.status, ok: response.ok, data };
    } catch (err) {
        return { status: 0, ok: false, data: null, error: err };
    }
}

function jsonBody(body) {
    return {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify(body),
    };
}

export const fetchHelp = (kind) => request(`/app/help_${kind}`);
export const fetchGitHub = () => request('/app/github');
export const fetchAbout = () => request('/app/about');
export const fetchKeys = () => request('/app/keys');
export const fetchLinks = () => request('/app/links');
export const sendEmail = (wizardData) => request('/api/send-email', jsonBody(wizardData));
export const fetchCreateGame = (body) => request('/games/rooms', jsonBody(body));
export const fetchJoinGame = (room, body) => request(`/games/rooms/${room}/join`, jsonBody(body));
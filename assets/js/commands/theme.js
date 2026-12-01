const THEMES = { 'tty': 'tty', 'white': 'white', 'matrix': 'matrix', 'pink': 'pink', 'rust': 'rust' };

export function applyTheme(name) {
    if (!THEMES[name]) return false;
    document.body.className = `theme-${THEMES[name]}`;
    localStorage.setItem('portfolio_theme', THEMES[name]);
    return true;
}

export function restoreTheme() {
    const saved = localStorage.getItem('portfolio_theme');
    if (saved && THEMES[saved]) document.body.className = `theme-${saved}`;
}

export function themeCommand(parsed, shell) {
    const themeName = parsed.args[0];
    if (!themeName) {
        shell.print('[Erro] Uso: theme NAME, help para ajuda');
        return;
    }

    if (!applyTheme(themeName)) {
        shell.print(`<span style='color:red;'>Tema desconhecido. Utiliza: ${Object.keys(THEMES).join(', ')}</span>`);
    }
}

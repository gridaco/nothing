const scheme = matchMedia('(prefers-color-scheme: dark)');
const apply = () => document.documentElement.classList.toggle('dark', scheme.matches);
apply();
scheme.addEventListener('change', apply);

import '@fontsource-variable/national-park/index.css';
import './style.css';
import {createRoot} from 'react-dom/client';
import {App} from './App';
import {Menu} from './Menu';
import {language} from './text';

document.documentElement.lang = language;
createRoot(document.getElementById('root')!).render(location.hash === '#menu' ? <Menu /> : <App />);

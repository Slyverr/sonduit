import { mount } from 'svelte';
import App from './App.svelte';
import { initNative } from '$lib/native.ts';
import './app.css';

initNative();

mount(App, { target: document.getElementById('app')! });

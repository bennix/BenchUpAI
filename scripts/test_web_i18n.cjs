const {test} = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const catalog = require('../assets/i18n/en.json');
const html = fs.readFileSync(path.join(__dirname, '../index.html'), 'utf8');
const startup = html.match(/<script id="startup-messages">([\s\S]*?)<\/script>/)[1];

function runStartup(document, fetch, localStorage) {
    return vm.runInNewContext(startup, {document, fetch, localStorage, Math: {random: () => 0, floor: Math.floor}});
}

test('the browser shell uses English catalog messages while loading', async () => {
    const loading = {};
    const attributes = {};
    const canvas = {setAttribute: (name, value) => { attributes[name] = value; }};
    const document = {
        getElementById: id => ({'benchup-canvas': canvas, 'loading-label': loading})[id],
    };
    await runStartup(document, async url => {
        assert.equal(url, 'assets/i18n/en.json');
        return {ok: true, json: async () => catalog};
    });
    assert.equal(document.title, 'Untitled model - BenchUp');
    assert.equal(attributes['aria-label'], 'BenchUp modeling workspace');
    assert.equal(loading.textContent, 'Making room for your next big idea…');
});

test('a late catalog response leaves the open project title intact', async () => {
    const document = {
        title: 'Workshop - BenchUp',
        getElementById: id => id === 'benchup-canvas' ? {setAttribute() {}} : null,
    };
    await runStartup(document, async () => ({ok: true, json: async () => catalog}));
    assert.equal(document.title, 'Workshop - BenchUp');
});

test('the saved Chinese locale applies to loading and canvas accessibility', async () => {
    const messages = require('../assets/i18n/zh.json');
    const loading = {};
    const canvas = {setAttribute(name, value) { this[name] = value; }};
    const document = {documentElement: {}, getElementById: id => id === 'benchup-canvas' ? canvas : loading};
    await runStartup(document, async url => {
        assert.equal(url, 'assets/i18n/zh.json');
        return {ok: true, json: async () => messages};
    }, {getItem: () => 'zh'});
    assert.equal(document.documentElement.lang, 'zh-CN');
    assert.equal(canvas['aria-label'], messages['web.canvas_label']);
    assert.equal(document.title, messages['web.initial_title']);
    assert.match(loading.textContent, /[\u3400-\u9fff]/);
});

import test from 'node:test';
import assert from 'node:assert/strict';

import {
    validateBranchName,
    validateCommitMessage,
} from './validate-commit-msg.mjs';

test('validateCommitMessage accepts valid Conventional Commits and merges', () => {
    assert.deepEqual(
        validateCommitMessage('feat(updater): add signed Windows updater'),
        []
    );
    assert.deepEqual(
        validateCommitMessage(
            'fix(sv-core,dvr): enforce private network SSRF toggle\n\n- Updates default policy.\n'
        ),
        []
    );
    assert.deepEqual(
        validateCommitMessage('Merge branch \'feat/in-app-updater\' into develop'),
        []
    );
});

test('validateCommitMessage rejects invalid formats, trailing dots, and missing blank line', () => {
    assert.ok(
        validateCommitMessage('added some stuff').some((d) =>
            d.includes('Conventional Commits')
        )
    );
    assert.ok(
        validateCommitMessage('fix(ui): Fix dialog focus.').length >= 1
    );
    assert.ok(
        validateCommitMessage('feat(ui): add button\nMissing blank line').some(
            (d) => d.includes('blank line')
        )
    );
});

test('validateBranchName accepts main, develop, release/next, and topic slugs', () => {
    assert.deepEqual(validateBranchName('main'), []);
    assert.deepEqual(validateBranchName('develop'), []);
    assert.deepEqual(validateBranchName('release/next'), []);
    assert.deepEqual(validateBranchName('release/v0.2.0'), []);
    assert.deepEqual(validateBranchName('feat/in-app-updater'), []);
    assert.deepEqual(validateBranchName('fix/dvr-ffmpeg-whitelist'), []);
    assert.deepEqual(validateBranchName('chore/git-commit-branch-rules'), []);
});

test('validateBranchName rejects unstructured branch names', () => {
    assert.ok(validateBranchName('random-branch').length > 0);
    assert.ok(validateBranchName('Feature/Upper').length > 0);
    assert.ok(validateBranchName('patch').length > 0);
});

# Spec Delta: laya-rust

## Purpose

Try the pinned Laya checkpoint on CPU with candle, then with ONNX Runtime if candle does not run. Keep Python out of the crate.

## ADDED Requirements

### Requirement: Local files only

WHEN the spike runner starts, THE SYSTEM SHALL read model files only from the local directory the caller names, and THE SYSTEM SHALL not open a network connection.

#### Scenario: Missing revision file

- WHEN the local directory has no `revision.txt`
- THEN the runner returns an error that names `revision.txt`
- AND the error text has no `http://` or `https://` URL

### Requirement: Pinned revision

WHEN the revision file is not exactly `ad9acb9735027bc4eabc1dfb2a15d58bfec0c772`, THE SYSTEM SHALL stop and SHALL name that full id in the error.

#### Scenario: Other revision

- WHEN the revision text is `deadbeef`
- THEN the check fails
- AND the error contains the full pinned id

#### Scenario: Prefix only

- WHEN the revision text is only `ad9acb97`
- THEN the check fails

### Requirement: Weight hash

WHEN the local weight file hash is not `891102d372688fc2a094dac56a384bc537b87c63f21f9f3dac0be2b7cbc8d86c`, THE SYSTEM SHALL stop before it loads the model.

#### Scenario: Wrong bytes

- WHEN `revision.txt` has the full pinned id
- AND `model.safetensors` is not that file
- THEN the candle answer is absent
- AND the error names the sha256 mismatch

### Requirement: Candle before ONNX

WHEN candle cannot run the checkpoint, THE SYSTEM SHALL keep the candle error, and THE SYSTEM SHALL try ONNX Runtime only when a local ONNX file exists.

#### Scenario: Decision table

- WHEN candle succeeds, THEN the next step is done
- WHEN candle fails and `model.onnx` exists, THEN the next step is the ONNX try
- WHEN candle fails and `model.onnx` is absent, THEN the runner stops the ONNX try

### Requirement: No Python in the crate

WHEN the pinned directory has no ONNX file, THE SYSTEM SHALL report that ONNX Runtime was not started, and THE SYSTEM SHALL not start a Python interpreter.

#### Scenario: Missing ONNX file

- WHEN `model.onnx` is absent
- THEN the status text names `model.onnx`
- AND the status text does not name Python
- AND the crate manifest does not name `pyo3`

### Requirement: Pin constant

THE SYSTEM SHALL expose the pin prefix `ad9acb97`.

#### Scenario: Constant

- WHEN a test reads the pin prefix
- THEN the value is `ad9acb97`
- AND the full recorded commit id starts with that prefix

## MODIFIED Requirements

None.

## REMOVED Requirements

None.

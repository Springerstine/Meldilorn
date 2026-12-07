// SPDX-License-Identifier: Apache-2.0 OR MIT
window.addEventListener("error", (event) => {
  const where = event.filename ? String(event.filename) : "";
  const message = String(event.message || event.error || "error");
  document.documentElement.dataset.bootError = where + " " + message;
});
window.addEventListener("unhandledrejection", (event) => {
  document.documentElement.dataset.bootError = String(event.reason || "rejection");
});

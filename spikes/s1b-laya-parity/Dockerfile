# SPDX-License-Identifier: Apache-2.0 OR MIT
FROM python:3.12-slim@sha256:5b5fe805d367f8f5a359ded6ab2652b7f9a206453ee6ee789c0045ba6ec15016
RUN useradd --create-home --uid 1000 spike
COPY wheels/ /wheels/
COPY s1b/pins/requirements.txt /opt/s1b/pins/requirements.txt
RUN python -m pip install --no-cache-dir --no-index --find-links=/wheels --require-hashes -r /opt/s1b/pins/requirements.txt \
    && rm -rf /wheels
COPY spike-s1-laya /usr/local/bin/spike-s1-laya
COPY s1b/ /opt/s1b/
RUN chmod 755 /usr/local/bin/spike-s1-laya /opt/s1b/measure.sh
USER spike
ENTRYPOINT ["/opt/s1b/measure.sh"]

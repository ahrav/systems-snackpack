import os, select

for first in ("queue", "counter"):
    fd = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
    try:
        with select.epoll() as ep:
            ep.register(fd, select.EPOLLIN)
            jobs = ["A"]
            os.eventfd_write(fd, 1)
            assert ep.poll(0)
            if first == "queue":
                batch, jobs = jobs, []
            else:
                count = os.eventfd_read(fd)
            jobs.append("B")
            os.eventfd_write(fd, 1)
            if first == "queue":
                count = os.eventfd_read(fd)
            else:
                batch, jobs = jobs, []
            print(first, count, batch, jobs, bool(ep.poll(0)))
    finally:
        os.close(fd)

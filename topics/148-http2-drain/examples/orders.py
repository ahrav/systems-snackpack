def order(stream, last, complete=False):
    if complete:
        return "use response"
    if stream > last:
        return "retry on new connection"
    return "check order"

for last in (2**31 - 1, 5):
    for stream in (3, 5, 7):
        print(last, stream, order(stream, last, stream == 3))

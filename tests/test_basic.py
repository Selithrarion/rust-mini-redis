import socket
import time

def send_command(sock, cmd_array):
    request = f"*{len(cmd_array)}\r\n".encode()
    for arg in cmd_array:
        arg_bytes = arg.encode()
        request += f"${len(arg_bytes)}\r\n".encode()
        request += arg_bytes
        request += b"\r\n"

    print(f"-> Sending: {request!r}")
    sock.sendall(request)
    response = sock.recv(1024)
    print(f"<- Received: {response!r}")
    return response


s = socket.create_connection(('127.0.0.1', 6379))

send_command(s, ["SET", "mykey", "hello world"])
time.sleep(0.01)
send_command(s, ["GET", "mykey"])
send_command(s, ["GET", "nonexistent"])
send_command(s, ["MYCOMMAND", "arg1"])